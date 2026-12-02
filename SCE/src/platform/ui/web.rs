use crate::platform::agent::AgentLoopController;
use crate::platform::execution_graph::api::ExternalApi;
use std::sync::Arc;
use std::sync::Mutex;

const HTML: &str = r#"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="UTF-8">
<meta name="viewport" content="width=device-width, initial-scale=1.0">
<title>Strata</title>
<style>
*{margin:0;padding:0;box-sizing:border-box}
body{font-family:-apple-system,BlinkMacSystemFont,"Segoe UI",Roboto,sans-serif;background:#1a1a2e;color:#e0e0e0;height:100vh;display:flex;flex-direction:column}
header{background:#16213e;padding:16px 24px;border-bottom:1px solid #0f3460}
header h1{font-size:18px;font-weight:600;color:#e94560}
#chat{flex:1;overflow-y:auto;padding:24px;display:flex;flex-direction:column;gap:16px}
.msg{max-width:80%;padding:12px 16px;border-radius:12px;line-height:1.5;font-size:14px}
.msg.user{background:#0f3460;align-self:flex-end;border-bottom-right-radius:4px}
.msg.assistant{background:#16213e;align-self:flex-start;border-bottom-left-radius:4px;border:1px solid #0f3460}
.msg pre{background:#0d1117;padding:8px;border-radius:6px;overflow-x:auto;margin-top:8px;font-size:13px}
.msg code{font-family:"SF Mono","Fira Code",monospace}
.typing{color:#888;font-style:italic;padding:12px 16px;font-size:14px}
#input-bar{display:flex;padding:16px 24px;gap:12px;border-top:1px solid #0f3460;background:#16213e}
#input{flex:1;padding:12px 16px;border-radius:8px;border:1px solid #0f3460;background:#1a1a2e;color:#e0e0e0;font-size:14px;outline:none}
#input:focus{border-color:#e94560}
#send{padding:12px 24px;border-radius:8px;border:none;background:#e94560;color:#fff;font-size:14px;font-weight:600;cursor:pointer}
#send:hover{background:#c73650}
#send:disabled{opacity:0.5;cursor:not-allowed}
.error{color:#e94560;padding:12px 16px;font-size:14px}
</style>
</head>
<body>
<header><h1>Strata</h1></header>
<div id="chat"></div>
<div id="input-bar">
<input id="input" type="text" placeholder="Type a message..." autofocus>
<button id="send" onclick="send()">Send</button>
</div>
<script>
const chat=document.getElementById('chat');
const input=document.getElementById('input');
const sendBtn=document.getElementById('send');
function addMsg(text,role){
 const div=document.createElement('div');
 div.className='msg '+role;
 div.textContent=text;
 chat.appendChild(div);
 chat.scrollTop=chat.scrollHeight;
}
async function send(){
 const msg=input.value.trim();
 if(!msg)return;
 input.value='';
 sendBtn.disabled=true;
 addMsg(msg,'user');
 const typing=document.createElement('div');
 typing.className='typing';
 typing.textContent='Thinking...';
 chat.appendChild(typing);
 try{
  const res=await fetch('/api/chat',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify({message:msg})});
  if(!res.ok)throw new Error('HTTP '+res.status);
  const data=await res.json();
  typing.remove();
  addMsg(data.response||data.error,'assistant');
 }catch(e){
  typing.remove();
  const div=document.createElement('div');
  div.className='error';
  div.textContent='Error: '+e.message;
  chat.appendChild(div);
 }finally{
  sendBtn.disabled=false;
  input.focus();
 }
}
input.addEventListener('keydown',e=>{if(e.key==='Enter')send()});
addMsg('Welcome to Strata. Type a message to begin.','assistant');
</script>
</body>
</html>"#;

pub struct WebServer;

impl WebServer {
    /// Start the web UI server.
    ///
    /// Binds to 127.0.0.1:{port} and serves:
    /// - `GET /` — chat UI HTML page
    /// - `GET /health` — health check
    /// - `POST /api/chat` — send message, get response
    ///
    /// Opens the browser unless `open_browser` is false.
    ///
    /// Routes ALL execution through AgentLoopController (not direct execute_graph).
    /// ExternalApi is used for read-only inspection (sessions, plans, memory).
    pub fn serve(port: u16, api: ExternalApi, controller: AgentLoopController, open_browser: bool) -> Result<(), String> {
        let addr = format!("127.0.0.1:{}", port);
        let server = tiny_http::Server::http(&addr)
            .map_err(|e| format!("Failed to start server: {}", e))?;
        println!("Strata web UI running at http://{}", addr);

        if open_browser {
            let _ = std::process::Command::new("open")
                .arg(format!("http://{}", addr))
                .spawn();
        }

        let api = Arc::new(Mutex::new(api));
        let controller = Arc::new(Mutex::new(controller));

        for mut request in server.incoming_requests() {
            let url = request.url().to_string();
            let method = request.method().as_str().to_string();

            let response: tiny_http::ResponseBox = match (method.as_str(), url.as_str()) {
                ("GET", "/") | ("GET", "/index.html") => {
                    html(HTML)
                }
                ("GET", "/health") => {
                    json(r#"{"status":"ok"}"#)
                }
                ("POST", "/api/chat") => {
                    let mut body = String::new();
                    if request.as_reader().read_to_string(&mut body).is_ok() {
                        handle_chat(&api, &controller, &body)
                    } else {
                        err_json("Failed to read request body")
                    }
                }
                _ => {
                    not_found()
                }
            };

            let _ = request.respond(response);
        }

        Ok(())
    }
}

fn handle_chat(
    api: &Arc<Mutex<ExternalApi>>,
    controller: &Arc<Mutex<AgentLoopController>>,
    body: &str,
) -> tiny_http::ResponseBox {
    let msg: serde_json::Value = match serde_json::from_str(body) {
        Ok(v) => v,
        Err(e) => return err_json(&format!("Invalid JSON: {}", e)),
    };
    let text = match msg.get("message").and_then(|m| m.as_str()) {
        Some(t) => t,
        None => return err_json("Missing 'message' field"),
    };

    // Route ALL execution through AgentLoopController (not direct execute_graph)
    let session = {
        let mut ctrl = match controller.lock() {
            Ok(c) => c,
            Err(e) => return err_json(&format!("Internal error: {}", e)),
        };
        let mut ext = match api.lock() {
            Ok(a) => a,
            Err(e) => return err_json(&format!("Internal error: {}", e)),
        };
        ctrl.run_loop(text, &mut *ext, 3)
    };
    let out = session
        .last_execution_result
        .as_ref()
        .and_then(|r| r.final_output.as_deref())
        .unwrap_or("No output");
    let body = serde_json::json!({"response": out});
    json(&body.to_string())
}

fn html(body: &str) -> tiny_http::ResponseBox {
    tiny_http::Response::from_string(body)
        .with_header(
            tiny_http::Header::from_bytes(&b"Content-Type"[..], &b"text/html; charset=utf-8"[..])
                .expect("Content-Type header is valid")
        )
        .boxed()
}

fn json(body: &str) -> tiny_http::ResponseBox {
    tiny_http::Response::from_string(body)
        .with_header(
            tiny_http::Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..])
                .expect("Content-Type header is valid")
        )
        .boxed()
}

fn err_json(msg: &str) -> tiny_http::ResponseBox {
    let json = serde_json::json!({"error": msg});
    tiny_http::Response::from_string(json.to_string())
        .with_status_code(400)
        .with_header(
            tiny_http::Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..])
                .expect("Content-Type header is valid")
        )
        .boxed()
}

fn not_found() -> tiny_http::ResponseBox {
    tiny_http::Response::from_string("Not Found".to_string())
        .with_status_code(404)
        .boxed()
}
