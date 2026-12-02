use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use tiny_http::{Header, Response, Server};

use crate::gui::bridge::{debug_trace::trace, RuntimeBridge};
use crate::gui::state::{ChatSession, Message, OnboardingState, now_timestamp};
use crate::runtime::session_manager::SessionManager;
use crate::runtime::OriginSource;

const PORT: u16 = 9876;
static REQUEST_COUNTER: AtomicU64 = AtomicU64::new(0);

struct AppState {
    bridge: RuntimeBridge,
    chats: Vec<ChatSession>,
    selected_chat: Option<usize>,
    authenticated: bool,
    user_id: String,
    onboarding: OnboardingState,
    onboarding_first_run: bool,
    #[allow(dead_code)]
    onboarding_completion_shown: bool,
    theme: String,
    active_model: String,
}

pub fn serve(daemon: crate::runtime::daemon::StrataDaemon) {
    crate::gui::bridge::debug_trace::init();
    let bridge = RuntimeBridge::new(daemon);
    let state = Arc::new(Mutex::new(AppState {
        bridge,
        chats: Vec::new(),
        selected_chat: None,
        authenticated: false,
        user_id: String::new(),
        onboarding: OnboardingState::NotStarted,
        onboarding_first_run: false,
        onboarding_completion_shown: false,
        theme: "Dark".into(),
        active_model: "None".into(),
    }));

    let server = Server::http(&format!("127.0.0.1:{}", PORT))
        .expect("Failed to start bridge HTTP server");
    eprintln!("[Strata Bridge] Listening on http://127.0.0.1:{}", PORT);

    let cors_allow = Header::from_bytes(
        &b"Access-Control-Allow-Origin"[..],
        &b"*"[..],
    )
    .unwrap();
    let cors_methods = Header::from_bytes(
        &b"Access-Control-Allow-Methods"[..],
        &b"GET, POST, OPTIONS"[..],
    )
    .unwrap();
    let cors_headers = Header::from_bytes(
        &b"Access-Control-Allow-Headers"[..],
        &b"Content-Type"[..],
    )
    .unwrap();

    for mut request in server.incoming_requests() {
        let req_id = REQUEST_COUNTER.fetch_add(1, Ordering::Relaxed);

        if request.method() == &tiny_http::Method::Options {
            let resp = Response::from_string("").with_header(cors_allow.clone())
                .with_header(cors_methods.clone())
                .with_header(cors_headers.clone());
            let _ = request.respond(resp);
            continue;
        }

        let url = request.url().to_string();
        let method = request.method().to_string();

        let mut body = String::new();
        if *request.method() == tiny_http::Method::Post {
            if let Err(e) = request.as_reader().read_to_string(&mut body) {
                trace(&format!("[req#{}] body read error: {}", req_id, e));
            }
        }

        trace(&format!("[req#{}] {} {}", req_id, method, url));
        let response = handle_request(&state, &method, &url, &body, req_id);
        trace(&format!("[req#{}] response: {} bytes", req_id, response.len()));

        let resp = Response::from_string(&response)
            .with_header(
                Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]).unwrap()
            )
            .with_header(cors_allow.clone())
            .with_header(cors_methods.clone())
            .with_header(cors_headers.clone());

        let _ = request.respond(resp);
    }
}

fn json_ok(data: &str) -> String {
    format!("{{\"ok\":true,{}}}", data)
}

fn json_error(msg: &str) -> String {
    let escaped = serde_json::to_string(msg).unwrap_or_else(|_| "\"\"".to_string());
    format!("{{\"ok\":false,\"error\":{}}}", escaped)
}

fn json_str(key: &str, value: &str) -> String {
    let escaped = serde_json::to_string(value).unwrap_or_else(|_| "\"\"".to_string());
    format!("\"{}\":{}", key, escaped)
}

fn handle_request(
    state: &Arc<Mutex<AppState>>,
    method: &str,
    url: &str,
    body: &str,
    req_id: u64,
) -> String {
    let path = url.split('?').next().unwrap_or(url);

    let result = match (method, path) {
        ("POST", "/api/login") => handle_login(state, body),
        ("POST", "/api/logout") => handle_logout(state),
        ("GET", "/api/chats") => handle_get_chats(state),
        ("POST", "/api/chats") => handle_create_chat(state, body),
        ("POST", p) if p.starts_with("/api/chats/") && p.ends_with("/select") => {
            let id_str = p.strip_prefix("/api/chats/").and_then(|s| s.strip_suffix("/select"));
            if let Some(id_str) = id_str {
                if let Ok(id) = id_str.parse::<usize>() {
                    return handle_select_chat(state, id);
                }
            }
            json_error("invalid chat id")
        }
        ("GET", p) if p.starts_with("/api/chats/") && p.ends_with("/messages") => {
            let id_str = p.strip_prefix("/api/chats/").and_then(|s| s.strip_suffix("/messages"));
            if let Some(id_str) = id_str {
                if let Ok(id) = id_str.parse::<usize>() {
                    return handle_get_messages(state, id);
                }
            }
            json_error("invalid chat id")
        }
        ("POST", p) if p.starts_with("/api/chats/") && p.ends_with("/messages") => {
            let id_str = p.strip_prefix("/api/chats/").and_then(|s| s.strip_suffix("/messages"));
            if let Some(id_str) = id_str {
                if let Ok(id) = id_str.parse::<usize>() {
                    return handle_send_message(state, id, body, req_id);
                }
            }
            json_error("invalid chat id")
        }
        ("GET", p) if p.starts_with("/api/chats/") && p.ends_with("/poll") => {
            let id_str = p.strip_prefix("/api/chats/").and_then(|s| s.strip_suffix("/poll"));
            if let Some(id_str) = id_str {
                if let Ok(id) = id_str.parse::<usize>() {
                    return handle_poll_messages(state, id);
                }
            }
            json_error("invalid chat id")
        }
        ("GET", "/api/status") => handle_get_status(state),
        ("GET", "/api/activity") => handle_get_activity(state),
        ("GET", "/api/settings") => handle_get_settings(state),
        ("POST", "/api/settings") => handle_update_settings(state, body),
        ("POST", "/api/onboarding/step1") => {
            let mut s = state.lock().unwrap();
            s.onboarding = OnboardingState::Step1Intro;
            json_ok(&json_str("state", "step1"))
        }
        ("POST", "/api/onboarding/step2") => {
            let mut s = state.lock().unwrap();
            s.onboarding = OnboardingState::Step2Examples;
            json_ok(&json_str("state", "step2"))
        }
        ("POST", "/api/onboarding/complete") => {
            let mut s = state.lock().unwrap();
            s.onboarding = OnboardingState::Completed;
            json_ok(&json_str("state", "completed"))
        }
        ("GET", "/api/onboarding") => {
            let s = state.lock().unwrap();
            let state_str = match s.onboarding {
                OnboardingState::NotStarted => "not_started",
                OnboardingState::Step1Intro => "step1",
                OnboardingState::Step2Examples => "step2",
                OnboardingState::Step3FirstExecution => "step3",
                OnboardingState::Completed => "completed",
            };
            let first_run = if s.onboarding_first_run { "true" } else { "false" };
            json_ok(&format!("{},\"first_run\":{}", json_str("state", state_str), first_run))
        }
        ("POST", "/api/execution/examples") => handle_run_example(state, body, req_id),
        _ => {
            if *method == *"OPTIONS" {
                json_ok("")
            } else {
                json_error("not found")
            }
        }
    };

    trace(&format!("[req#{}] result ok={}", req_id, result.contains("\"ok\":true")));
    result
}

fn handle_login(state: &Arc<Mutex<AppState>>, body: &str) -> String {
    let user_id = parse_json_string(body, "user_id").unwrap_or("default");
    let mut s = state.lock().unwrap();

    let session_id = s.bridge.create_session(user_id);
    match session_id {
        Some(sid) => {
            // Collect known session IDs from the backend (e.g., restored from persistence)
            let known_sessions = {
                let sm = s.bridge.daemon().session_manager_ref();
                let ids: Vec<(String, Option<String>)> = sm.all_session_ids().iter()
                    .filter(|id| id.starts_with("ui_"))
                    .map(|id| {
                        let tag = sm.get_context_tag(id).map(|t| t.to_string());
                        (id.clone(), tag)
                    })
                    .collect();
                ids
            };

            // Rebuild chats Vec from backend state
            s.chats.clear();
            for (sid_str, tag) in &known_sessions {
                if let Some(idx_str) = sid_str.strip_prefix("ui_chat_") {
                    if let Ok(idx) = idx_str.parse::<usize>() {
                        while s.chats.len() <= idx {
                            s.chats.push(ChatSession::new("New Conversation"));
                        }
                        s.chats[idx].title = tag.clone().unwrap_or_else(|| "New Conversation".to_string());
                    }
                }
            }

            let onboarding_completed = s.onboarding == OnboardingState::Completed;
            if !onboarding_completed {
                s.onboarding = OnboardingState::NotStarted;
            }
            s.authenticated = true;
            s.user_id = user_id.to_string();
            json_ok(&format!(
                "{},\"session_id\":\"{}\",\"onboarding_completed\":{}",
                json_str("user_id", user_id),
                sid,
                if onboarding_completed { "true" } else { "false" }
            ))
        }
        None => json_error("login failed: invalid user"),
    }
}

fn handle_logout(state: &Arc<Mutex<AppState>>) -> String {
    let mut s = state.lock().unwrap();
    s.bridge.logout();
    s.authenticated = false;
    s.user_id.clear();
    s.chats.clear();
    s.selected_chat = None;
    json_ok("")
}

fn handle_get_chats(state: &Arc<Mutex<AppState>>) -> String {
    let s = state.lock().unwrap();
    let mut items = Vec::new();

    // Only return chats that have a backend session registered
    for (i, chat) in s.chats.iter().enumerate() {
        if s.bridge.chat_session_exists(i) {
            let title_escaped = serde_json::to_string(&chat.title).unwrap_or_else(|_| "\"\"".to_string());
            items.push(format!(
                "{{\"id\":{},\"title\":{},\"message_count\":{}}}",
                i, title_escaped, chat.messages.len()
            ));
        }
    }
    let json = format!("\"chats\":[{}]", items.join(","));
    json_ok(&json)
}

fn handle_create_chat(state: &Arc<Mutex<AppState>>, body: &str) -> String {
    let title = parse_json_string(body, "title").unwrap_or("New Conversation");
    let mut s = state.lock().unwrap();

    // Register the chat session in the backend eagerly (not lazily on first message)
    let id = s.chats.len();
    s.bridge.register_chat(id);

    // Store the title as context tag on the session for persistence
    let sid = SessionManager::generate_id(&OriginSource::Ui, &format!("chat_{}", id));
    {
        let sm = s.bridge.daemon().session_manager();
        sm.set_context_tag(&sid, title);
    }

    s.chats.push(ChatSession::new(title));
    s.selected_chat = Some(id);
    let title_escaped = serde_json::to_string(title).unwrap_or_else(|_| "\"\"".to_string());
    json_ok(&format!("\"id\":{},\"title\":{}", id, title_escaped))
}

fn handle_select_chat(state: &Arc<Mutex<AppState>>, chat_id: usize) -> String {
    let mut s = state.lock().unwrap();

    // Validate chat exists in backend
    if !s.bridge.chat_session_exists(chat_id) {
        return json_error("chat session not found in backend");
    }

    // Validate it's within our local cache
    if chat_id >= s.chats.len() {
        return json_error("chat not found");
    }

    s.selected_chat = Some(chat_id);
    let title_escaped = serde_json::to_string(&s.chats[chat_id].title).unwrap_or_default();
    json_ok(&format!("\"id\":{},\"title\":{}", chat_id, title_escaped))
}

fn handle_get_messages(state: &Arc<Mutex<AppState>>, chat_id: usize) -> String {
    let s = state.lock().unwrap();
    let Some(chat) = s.chats.get(chat_id) else {
        return json_error("chat not found");
    };
    let mut msgs = Vec::new();
    for msg in &chat.messages {
        let role = if msg.role == crate::gui::state::MessageRole::User { "user" } else { "assistant" };
        msgs.push(format!(
            "{{\"role\":\"{}\",\"content\":{},\"timestamp\":\"{}\"}}",
            role,
            serde_json::to_string(&msg.content).unwrap_or_default(),
            msg.timestamp
        ));
    }
    let title = &chat.title;
    let title_json = serde_json::to_string(title).unwrap_or_default();
    json_ok(&format!(
        "\"id\":{},\"title\":{},\"messages\":[{}]",
        chat_id, title_json, msgs.join(",")
    ))
}

fn handle_send_message(state: &Arc<Mutex<AppState>>, chat_id: usize, body: &str, req_id: u64) -> String {
    let text = parse_json_string(body, "text").unwrap_or("");
    if text.is_empty() {
        return json_error("empty message");
    }

    let mut s = state.lock().unwrap();

    // Ensure chat exists locally
    if chat_id >= s.chats.len() {
        trace(&format!("[req#{}] chat_id {} out of range ({})", req_id, chat_id, s.chats.len()));
        return json_error("chat not found");
    }

    // Verify authenticated session
    if !s.authenticated || s.user_id.is_empty() {
        trace(&format!("[req#{}] unauthenticated send attempt", req_id));
        return json_error("not authenticated");
    }

    // Ensure backend session exists (register if missing, e.g. from persistence restoration)
    if !s.bridge.chat_session_exists(chat_id) {
        trace(&format!("[req#{}] chat {} has no backend session, registering now", req_id, chat_id));
        s.bridge.register_chat(chat_id);
    }

    trace(&format!("[req#{}] send: user={} chat={} text=\"{}\"",
        req_id, s.user_id, chat_id, text.chars().take(50).collect::<String>()));

    let now = now_timestamp();

    // Add user message
    if let Some(chat) = s.chats.get_mut(chat_id) {
        chat.messages.push(Message::user(text, &now));
    }

    // Verify daemon is running before sending
    if !s.bridge.is_running() {
        trace(&format!("[req#{}] daemon not running", req_id));
        if let Some(chat) = s.chats.get_mut(chat_id) {
            chat.messages.push(Message::assistant("Strata couldn't complete that action. The backend is not running.", &now_timestamp()));
        }
        return json_ok("\"pending\":false");
    }

    // Send via bridge
    trace(&format!("[req#{}] executing through runtime...", req_id));
    let response_text = s.bridge.send_user_message(text, chat_id);
    trace(&format!("[req#{}] execution complete, response length={}", req_id, response_text.len()));

    // Add assistant response (format_response already produces user-friendly text)
    let final_text = if response_text.is_empty() {
        "Strata completed that action.".to_string()
    } else {
        response_text
    };
    if let Some(chat) = s.chats.get_mut(chat_id) {
        chat.messages.push(Message::assistant(&final_text, &now_timestamp()));
    }

    // Track first execution for onboarding
    if s.onboarding == OnboardingState::Step2Examples {
        s.onboarding_first_run = true;
        s.onboarding = OnboardingState::Step3FirstExecution;
    }

    json_ok("\"pending\":false")
}

fn handle_poll_messages(state: &Arc<Mutex<AppState>>, chat_id: usize) -> String {
    let s = state.lock().unwrap();
    let Some(chat) = s.chats.get(chat_id) else {
        return json_error("chat not found");
    };
    let count = chat.messages.len();
    json_ok(&format!("\"message_count\":{},\"done\":true", count))
}

fn handle_get_status(state: &Arc<Mutex<AppState>>) -> String {
    let s = state.lock().unwrap();
    let running = s.bridge.is_running();
    json_ok(&format!(
        "{},{},\"version\":\"0.23.0\",\"authenticated\":{}",
        json_str("status", if running { "connected" } else { "disconnected" }),
        json_str("active_model", &s.active_model),
        if s.authenticated { "true" } else { "false" }
    ))
}

fn handle_get_activity(state: &Arc<Mutex<AppState>>) -> String {
    let s = state.lock().unwrap();
    let traces = s.bridge.get_latest_execution_trace(20);
    let entries: Vec<String> = traces.iter().map(|evt| {
        let outcome = format!("{:?}", evt.outcome);
        format!(
            "{{\"event_type\":\"execution\",\"summary\":{},\"outcome\":{},\"timestamp\":\"{}\"}}",
            serde_json::to_string(&evt.resolved_action).unwrap_or_default(),
            serde_json::to_string(&outcome).unwrap_or_default(),
            now_timestamp()
        )
    }).collect();
    json_ok(&format!("\"entries\":[{}]", entries.join(",")))
}

fn handle_get_settings(state: &Arc<Mutex<AppState>>) -> String {
    let s = state.lock().unwrap();
    json_ok(&format!(
        "{},{},\"language\":\"English\",\"display_name\":\"{}\"",
        json_str("theme", &s.theme),
        json_str("active_model", &s.active_model),
        s.user_id
    ))
}

fn handle_update_settings(state: &Arc<Mutex<AppState>>, body: &str) -> String {
    let mut s = state.lock().unwrap();
    if let Some(theme) = parse_json_string(body, "theme") {
        s.theme = theme.to_string();
    }
    json_ok("")
}

fn handle_run_example(state: &Arc<Mutex<AppState>>, body: &str, _req_id: u64) -> String {
    let prompt = parse_json_string(body, "prompt").unwrap_or("");
    if prompt.is_empty() {
        return json_error("no prompt");
    }

    let mut s = state.lock().unwrap();

    // Create a new chat for the example with backend session
    let title = parse_json_string(body, "title").unwrap_or("Example");
    let id = s.chats.len();
    s.bridge.register_chat(id);
    s.chats.push(ChatSession::new(title));
    s.selected_chat = Some(id);

    let now = now_timestamp();

    // Add user message
    if let Some(chat) = s.chats.get_mut(id) {
        chat.messages.push(Message::user(prompt, &now));
    }

    // Execute via bridge
    let response_text = s.bridge.send_user_message(prompt, id);

    // Add response
    if let Some(chat) = s.chats.get_mut(id) {
        let final_text = if response_text.contains("error") || response_text.contains("failed") || response_text.contains("Error") {
            format!("The task could not be completed. Please try again or choose a simpler action.\n\n{}", response_text)
        } else {
            response_text
        };
        chat.messages.push(Message::assistant(&final_text, &now_timestamp()));
    }

    s.onboarding_first_run = true;
    s.onboarding = OnboardingState::Step3FirstExecution;

    json_ok(&format!("\"chat_id\":{}", id))
}

fn parse_json_string<'a>(body: &'a str, key: &str) -> Option<&'a str> {
    let pattern = format!("\"{}\":\"", key);
    let start = body.find(&pattern)?;
    let value_start = start + pattern.len();
    let remaining = &body[value_start..];
    let end = remaining.find('"')?;
    Some(&remaining[..end])
}
