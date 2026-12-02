use eframe::egui;
use eframe::egui::{Align2, ViewportBuilder};

use crate::gui::bridge::RuntimeBridge;
use crate::gui::control_surface::control_surface_state::{ControlSurfaceState, PermissionMode};
use crate::gui::control_surface::integration;
use crate::gui::icons::{self, Icon};
use crate::gui::panels::chats_panel::render_chats_panel;
use crate::gui::panels::conversation_panel::render_conversation_panel;
use crate::gui::state::{SettingsTab, UiState};
use crate::gui::theme::{self, Theme};

/// The desktop GUI application.
pub struct StrataDesktopApp {
    state: UiState,
    bridge: RuntimeBridge,
    control_surface: ControlSurfaceState,
}

impl StrataDesktopApp {
    pub fn new(bridge: RuntimeBridge) -> Self {
        let mut state = UiState::default();
        // Restore persisted conversations from the previous session.
        let chats = crate::gui::persistence::load_chats();
        if !chats.is_empty() {
            state.selected_chat_index = Some(chats.len() - 1);
            state.chat_sessions = chats;
        }
        StrataDesktopApp {
            state,
            bridge,
            control_surface: ControlSurfaceState::default(),
        }
    }
}

impl eframe::App for StrataDesktopApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let theme = Theme::for_name(&self.state.theme);
        theme::apply(ui.ctx(), &theme);

        integration::sync_control_surface(&mut self.bridge, &mut self.control_surface);

        // Left sidebar — New Chat + history (always visible).
        egui::Panel::left("chats_panel")
            .resizable(true)
            .default_size(248.0)
            .min_size(200.0)
            .show_inside(ui, |ui| {
                render_chats_panel(ui, &mut self.state, &mut self.bridge, &theme);
            });

        // Main area: top bar + a centered, max-width content column.
        egui::CentralPanel::default()
            .frame(
                egui::Frame::default()
                    .fill(theme.palette.bg)
                    .inner_margin(egui::Margin::symmetric(0, 0)),
            )
            .show_inside(ui, |ui| {
                render_top_bar(ui, &mut self.state, &theme);
                ui.add_space(2.0);

                let max_w = 860.0_f32;
                let avail = ui.available_width();
                let gutter = ((avail - max_w) / 2.0).max(0.0);

                ui.horizontal(|ui| {
                    ui.add_space(gutter);
                    ui.vertical(|ui| {
                        ui.set_max_width(max_w);
                        let avail_h = ui.available_height();
                        ui.set_min_height(avail_h);
                        render_conversation_panel(
                            ui,
                            &mut self.state,
                            &mut self.bridge,
                            &mut self.control_surface,
                            &theme,
                        );
                    });
                    ui.add_space(gutter);
                });
            });

        if self.state.show_settings {
            render_settings_modal(
                ui.ctx(),
                &mut self.state,
                &mut self.bridge,
                &mut self.control_surface,
                &theme,
            );
        }

        if self.state.show_verify {
            render_verify_modal(ui.ctx(), &mut self.state, &theme);
        }

        if self.state.show_policy {
            render_policy_modal(ui.ctx(), &mut self.state, &theme);
        }
    }
}

fn render_top_bar(ui: &mut egui::Ui, state: &mut UiState, theme: &Theme) {
    let p = theme.palette;
    egui::Frame {
        fill: p.bg,
        inner_margin: egui::Margin::symmetric(14, 10),
        ..egui::Frame::default()
    }
    .show(ui, |ui| {
        ui.horizontal(|ui| {
            // Theme toggle (left, where a logo would be — no logo/mark).
            let icon_resp = ui.add(
                egui::Button::new("")
                    .frame(false)
                    .min_size(egui::vec2(28.0, 28.0)),
            );
            icons::draw(ui, Icon::Theme, 16.0, p.text_muted);
            if icon_resp.clicked() {
                state.theme = if theme.is_dark() {
                    "Cream".into()
                } else {
                    "Espresso".into()
                };
            }

            ui.add_space(8.0);
            ui.label(egui::RichText::new("Strata").strong().color(p.text));

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                // Settings gear
                let gear = ui.add(
                    egui::Button::new("")
                        .frame(false)
                        .min_size(egui::vec2(28.0, 28.0)),
                );
                icons::draw(ui, Icon::Settings, 16.0, p.text_muted);
                if gear.clicked() {
                    state.show_settings = true;
                }

                ui.add_space(8.0);
                // Policy simulator (dry-run).
                let policy = ui.add(
                    egui::Button::new("")
                        .frame(false)
                        .min_size(egui::vec2(28.0, 28.0)),
                );
                icons::draw(ui, Icon::Activity, 16.0, p.text_muted);
                if policy.clicked() {
                    state.policy_outcome = None;
                    state.show_policy = true;
                }

                ui.add_space(8.0);
                // Verify (trust) — opens the invariant verification report.
                let verify = ui.add(
                    egui::Button::new("")
                        .frame(false)
                        .min_size(egui::vec2(28.0, 28.0)),
                );
                icons::draw(ui, Icon::Verify, 16.0, p.text_muted);
                if verify.clicked() {
                    state.verify_report = None;
                    state.show_verify = true;
                }

                ui.add_space(8.0);
                // Connection pill
                egui::Frame {
                    fill: p.panel_alt,
                    inner_margin: egui::Margin::symmetric(8, 2),
                    corner_radius: egui::CornerRadius::same(theme.radius),
                    stroke: egui::Stroke::new(1.0_f32, p.border),
                    ..egui::Frame::default()
                }
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let (_dot_resp, dot) =
                            ui.allocate_painter([7.0, 7.0].into(), egui::Sense::hover());
                        dot.circle_filled(egui::pos2(3.5, 3.5), 3.5, p.ok);
                        ui.label(
                            egui::RichText::new(&state.connection_status)
                                .color(p.text_muted)
                                .size(11.0),
                        );
                    });
                });
            });
        });
    });
    ui.separator();
}

fn render_settings_modal(
    ctx: &egui::Context,
    state: &mut UiState,
    bridge: &mut RuntimeBridge,
    control_surface: &mut ControlSurfaceState,
    theme: &Theme,
) {
    let tab_names = [
        SettingsTab::General,
        SettingsTab::Models,
        SettingsTab::Permissions,
        SettingsTab::Memory,
        SettingsTab::About,
    ];

    egui::Window::new("Settings")
        .id(egui::Id::new("settings_modal"))
        .default_size([460.0, 520.0])
        .collapsible(false)
        .resizable(true)
        .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                for tab in &tab_names {
                    let selected = state.settings_tab == *tab;
                    if ui.selectable_label(selected, tab.label()).clicked() {
                        state.settings_tab = *tab;
                    }
                }
            });
            ui.add_space(8.0);
            ui.separator();
            ui.add_space(8.0);

            egui::ScrollArea::vertical()
                .auto_shrink([false; 2])
                .show(ui, |ui| {
                    match state.settings_tab {
                        SettingsTab::General => render_settings_general(ui, state, bridge, theme),
                        SettingsTab::Models => render_settings_models(ui, state, theme),
                        SettingsTab::Permissions => {
                            render_settings_permissions(ui, control_surface, theme)
                        }
                        SettingsTab::Memory => render_settings_memory(ui, state, theme),
                        SettingsTab::About => render_settings_about(ui, theme),
                    }
                });

            ui.add_space(8.0);
            ui.separator();
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Done").clicked() {
                        state.show_settings = false;
                    }
                });
            });
        });
}

fn render_settings_general(ui: &mut egui::Ui, state: &mut UiState, bridge: &mut RuntimeBridge, theme: &Theme) {
    let p = theme.palette;
    ui.heading("General");
    ui.add_space(8.0);

    section_card(ui, theme, "Account", |ui| {
        ui.horizontal(|ui| {
            ui.label("User:");
            ui.colored_label(p.ok, &state.auth.user_id);
        });
        ui.add_space(8.0);
        if ui.button("Reset session").clicked() {
            bridge.logout();
            state.reset_on_logout();
        }
    });

    ui.add_space(12.0);

    section_card(ui, theme, "Appearance", |ui| {
        ui.horizontal(|ui| {
            ui.label("Theme:");
            let themes = ["Cream", "Espresso", "System"];
            egui::ComboBox::from_id_salt("theme_select")
                .selected_text(theme.name.label())
                .show_ui(ui, |ui| {
                    for t in &themes {
                        ui.selectable_value(&mut state.theme, t.to_string(), *t);
                    }
                });
        });
        ui.add_space(6.0);
        ui.label(
            egui::RichText::new("Cream is the default warm palette. Espresso is the dark alternative.")
                .color(p.text_muted),
        );
    });

    ui.add_space(12.0);

    section_card(ui, theme, "Preferences", |ui| {
        ui.horizontal(|ui| {
            ui.label("Display Name:");
            ui.text_edit_singleline(&mut state.display_name);
        });
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.label("Language:");
            ui.text_edit_singleline(&mut state.preferred_language);
        });
    });
}

fn render_settings_models(ui: &mut egui::Ui, state: &mut UiState, theme: &Theme) {
    let p = theme.palette;
    ui.heading("Models");
    ui.add_space(4.0);
    ui.label(
        egui::RichText::new("Connect a provider to enable live model responses.")
            .color(p.text_muted),
    );
    ui.add_space(10.0);

    let count = state.providers.len();
    for i in 0..count {
        let is_active = state.active_model == state.providers[i].model
            && state.providers[i].connected;

        let title = state.providers[i].label.to_string();
        let status = state.providers[i].status.clone();
        let connected = state.providers[i].connected;

        section_card(ui, theme, &title, |ui| {
            ui.horizontal(|ui| {
                let dot_color = if connected { p.ok } else { p.text_muted };
                let (_r, dot) = ui.allocate_painter([7.0, 7.0].into(), egui::Sense::hover());
                dot.circle_filled(egui::pos2(3.5, 3.5), 3.5, dot_color);
                ui.add_space(4.0);
                ui.label(egui::RichText::new(&status).color(if connected { p.ok } else { p.text_muted }));
                if is_active {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(egui::RichText::new("Active").color(p.accent).strong());
                    });
                }
            });
            ui.add_space(6.0);

            let is_ollama = state.providers[i].id == "ollama";
            if !is_ollama {
                ui.horizontal(|ui| {
                    ui.label("API Key:");
                    let mut key = state.providers[i].api_key.clone();
                    if ui
                        .add(egui::TextEdit::singleline(&mut key).password(true).desired_width(ui.available_width() - 70.0))
                        .changed()
                    {
                        state.providers[i].api_key = key;
                    }
                });
                ui.add_space(4.0);
            }

            ui.horizontal(|ui| {
                ui.label("Endpoint:");
                let mut url = state.providers[i].base_url.clone();
                if ui
                    .add(egui::TextEdit::singleline(&mut url).desired_width(ui.available_width() - 70.0))
                    .changed()
                {
                    state.providers[i].base_url = url;
                }
            });
            ui.add_space(4.0);

            ui.horizontal(|ui| {
                ui.label("Model:");
                let mut model = state.providers[i].model.clone();
                if ui
                    .add(egui::TextEdit::singleline(&mut model).desired_width(ui.available_width() - 70.0))
                    .changed()
                {
                    state.providers[i].model = model;
                }
            });
            ui.add_space(8.0);

            ui.horizontal(|ui| {
                let mut enabled = state.providers[i].enabled;
                if ui.checkbox(&mut enabled, "Enabled").changed() {
                    state.providers[i].enabled = enabled;
                    if enabled {
                        state.active_model = state.providers[i].model.clone();
                        state.connection_status = if state.providers[i].connected {
                            "Connected".into()
                        } else {
                            "Not connected".into()
                        };
                    }
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Connect").clicked() {
                        let result = crate::gui::models::test_connection(&state.providers[i]);
                        match result {
                            Ok(model) => {
                                let prov = &mut state.providers[i];
                                prov.connected = true;
                                prov.status = "Connected".into();
                                prov.enabled = true;
                                state.active_model = model;
                                state.connection_status = "Connected".into();
                            }
                            Err(e) => {
                                let prov = &mut state.providers[i];
                                prov.connected = false;
                                prov.status = format!("Error: {}", e);
                            }
                        }
                    }
                });
            });
        });
        ui.add_space(8.0);
    }

    ui.add_space(4.0);
    ui.label(format!("Active model: {}", state.active_model));
}

fn render_settings_permissions(
    ui: &mut egui::Ui,
    control_surface: &mut ControlSurfaceState,
    theme: &Theme,
) {
    let p = theme.palette;
    ui.heading("Permissions");
    ui.add_space(8.0);

    section_card(ui, theme, "Approval Mode", |ui| {
        ui.label("Choose how Strata handles action approvals:");
        ui.add_space(6.0);
        let modes = [
            (PermissionMode::AutoSafe, "Automatic", "Allow safe actions automatically."),
            (PermissionMode::AskOnRisk, "Ask on risk", "Confirm risky actions before running."),
            (PermissionMode::Manual, "Manual", "Confirm every action before execution."),
        ];
        for (mode, label, desc) in modes {
            let selected = control_surface.permission_mode == mode;
            if ui.selectable_label(selected, label).clicked() {
                control_surface.permission_mode = mode;
            }
            ui.label(egui::RichText::new(desc).size(12.0).color(p.text_muted));
            ui.add_space(4.0);
        }
    });

    ui.add_space(12.0);

    section_card(ui, theme, "System Access", |ui| {
        ui.label("Application access controls and system permission status.");
        ui.add_space(6.0);
        for line in ["File System: Allowed", "Network: Allowed", "Process: Allowed"] {
            ui.label(egui::RichText::new(line).color(p.ok));
        }
    });
}

fn render_settings_memory(ui: &mut egui::Ui, state: &mut UiState, theme: &Theme) {
    let p = theme.palette;
    ui.heading("Memory");
    ui.add_space(8.0);

    section_card(ui, theme, "Conversation History", |ui| {
        let n = state.chat_sessions.len();
        ui.label(format!("{} conversation(s) in this session.", n));
        ui.add_space(8.0);
        let has_chats = !state.chat_sessions.is_empty();
        if ui
            .add_enabled(has_chats, egui::Button::new("Clear conversation history"))
            .clicked()
        {
            state.chat_sessions.clear();
            state.selected_chat_index = None;
            state.input_text.clear();
            crate::gui::persistence::clear_chats();
        }
        if !has_chats {
            ui.label(egui::RichText::new("Nothing to clear.").color(p.text_muted));
        }
    });

    ui.add_space(12.0);

    section_card(ui, theme, "About Memory", |ui| {
        ui.label(
            egui::RichText::new("Strata keeps continuity across your conversations in a session.")
                .color(p.text_muted),
        );
    });
}

fn render_settings_about(ui: &mut egui::Ui, theme: &Theme) {
    ui.heading("About");
    ui.add_space(8.0);
    section_card(ui, theme, "Strata", |ui| {
        ui.label("Version: 0.23.0");
        ui.label("Build: M7");
        ui.label("License: Proprietary");
        ui.add_space(8.0);
        ui.label("System: macOS (ARM64)");
        ui.label("Framework: eframe / egui");
    });
}

fn render_verify_modal(ctx: &egui::Context, state: &mut UiState, theme: &Theme) {
    use crate::verification::{verify_all, InvariantStatus};

    let p = theme.palette;

    // Compute the report once per open, then reuse the cached result.
    if state.verify_report.is_none() {
        state.verify_report = Some(verify_all());
    }

    egui::Window::new("Verification")
        .id(egui::Id::new("verify_modal"))
        .default_size([520.0, 560.0])
        .collapsible(false)
        .resizable(true)
        .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            let report = state.verify_report.as_ref().unwrap();

            ui.horizontal(|ui| {
                let (color, glyph) = if report.is_all_passed() {
                    (p.ok, "All invariants passed")
                } else {
                    (p.danger, "Some invariants failed")
                };
                let (_r, dot) = ui.allocate_painter([9.0, 9.0].into(), egui::Sense::hover());
                dot.circle_filled(egui::pos2(4.5, 4.5), 4.5, color);
                ui.add_space(6.0);
                ui.label(egui::RichText::new(glyph).strong().color(color));
            });

            ui.add_space(4.0);
            ui.label(
                egui::RichText::new(format!(
                    "{} of {} passed, {} failed",
                    report.passed, report.total, report.failed
                ))
                .color(p.text_muted),
            );

            ui.add_space(8.0);
            ui.separator();
            ui.add_space(8.0);

            egui::ScrollArea::vertical()
                .auto_shrink([false; 2])
                .show(ui, |ui| {
                    for result in &report.results {
                        let (dot_color, status_label) = match result.status {
                            InvariantStatus::Passed => (p.ok, "PASS"),
                            InvariantStatus::Failed => (p.danger, "FAIL"),
                        };
                        ui.horizontal(|ui| {
                            let (_r, dot) =
                                ui.allocate_painter([7.0, 7.0].into(), egui::Sense::hover());
                            dot.circle_filled(egui::pos2(3.5, 3.5), 3.5, dot_color);
                            ui.add_space(6.0);
                            ui.label(
                                egui::RichText::new(&result.invariant_id.0)
                                    .color(p.text)
                                    .monospace(),
                            );
                            ui.label(
                                egui::RichText::new(format!("{:?}", result.layer))
                                    .color(p.text_muted)
                                    .size(11.0),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.label(
                                        egui::RichText::new(status_label)
                                            .color(dot_color)
                                            .size(11.0)
                                            .strong(),
                                    );
                                },
                            );
                        });
                        if let InvariantStatus::Failed = result.status {
                            if !result.reason.is_empty() {
                                ui.label(
                                    egui::RichText::new(&result.reason)
                                        .color(p.danger)
                                        .size(11.0),
                                );
                            }
                        }
                        ui.add_space(2.0);
                    }
                });

            ui.add_space(8.0);
            ui.separator();
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Done").clicked() {
                        state.show_verify = false;
                    }
                });
            });
        });
}

fn load_policy_rules() -> Vec<crate::cognition::policy::types::PolicyRule> {
    use crate::cognition::policy::engine::load_rules_from_file;
    let config = crate::config::StrataConfig::load();
    if let Some(path) = config.policy_rules_path {
        if let Ok(rules) = load_rules_from_file(&path) {
            return rules;
        }
    }
    Vec::new()
}

fn render_policy_modal(ctx: &egui::Context, state: &mut UiState, theme: &Theme) {
    use crate::cognition::policy::simulator::simulate_input;
    use crate::cognition::policy::types::PolicyStatus;

    let p = theme.palette;

    egui::Window::new("Policy Simulator")
        .id(egui::Id::new("policy_modal"))
        .default_size([540.0, 520.0])
        .collapsible(false)
        .resizable(true)
        .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            ui.heading("Policy Simulator");
            ui.add_space(4.0);
            ui.label(
                egui::RichText::new(
                    "Dry-run a request through the policy engine. Nothing is executed or persisted.",
                )
                .color(p.text_muted),
            );
            ui.add_space(10.0);

            ui.horizontal(|ui| {
                ui.label("Request:");
                ui.add(
                    egui::TextEdit::singleline(&mut state.policy_input)
                        .desired_width(ui.available_width() - 90.0)
                        .hint_text("e.g. find nodes danger:true"),
                );
            });
            ui.add_space(8.0);

            ui.horizontal(|ui| {
                if ui.button("Simulate").clicked() {
                    let rules = load_policy_rules();
                    state.policy_outcome = Some(simulate_input(&state.policy_input, &rules));
                }
            });

            if let Some(outcome) = &state.policy_outcome {
                ui.add_space(10.0);
                ui.separator();
                ui.add_space(10.0);

                ui.label(egui::RichText::new(&outcome.explanation).monospace().color(p.text));
                ui.add_space(8.0);

                ui.horizontal(|ui| {
                    for (label, count) in [
                        ("approved", outcome.approved),
                        ("blocked", outcome.blocked),
                        ("modified", outcome.modified),
                        ("deferred", outcome.deferred),
                    ] {
                        theme::components::badge(
                            ui,
                            theme,
                            &format!("{}: {}", label, count),
                            match label {
                                "approved" => theme::components::BadgeKind::Ok,
                                "blocked" => theme::components::BadgeKind::Danger,
                                "modified" => theme::components::BadgeKind::Warn,
                                _ => theme::components::BadgeKind::Neutral,
                            },
                        );
                        ui.add_space(4.0);
                    }
                });

                ui.add_space(8.0);
                egui::ScrollArea::vertical()
                    .auto_shrink([false; 2])
                    .show(ui, |ui| {
                        for decision in &outcome.decisions {
                            let (color, label) = match decision.status {
                                PolicyStatus::Approved => (p.ok, "APPROVED"),
                                PolicyStatus::Rejected => (p.danger, "BLOCKED"),
                                PolicyStatus::Modified => (p.warn, "MODIFIED"),
                                PolicyStatus::Deferred => (p.text_muted, "DEFERRED"),
                            };
                            ui.horizontal(|ui| {
                                let (_r, dot) =
                                    ui.allocate_painter([7.0, 7.0].into(), egui::Sense::hover());
                                dot.circle_filled(egui::pos2(3.5, 3.5), 3.5, color);
                                ui.add_space(6.0);
                                ui.label(
                                    egui::RichText::new(&decision.event_id)
                                        .monospace()
                                        .color(p.text),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        ui.label(
                                            egui::RichText::new(label)
                                                .color(color)
                                                .size(11.0)
                                                .strong(),
                                        );
                                    },
                                );
                            });
                            if !decision.reason.is_empty() {
                                ui.label(
                                    egui::RichText::new(&decision.reason)
                                        .color(p.text_muted)
                                        .size(11.0),
                                );
                            }
                            ui.add_space(2.0);
                        }
                    });
            }

            ui.add_space(8.0);
            ui.separator();
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Done").clicked() {
                        state.show_policy = false;
                    }
                });
            });
        });
}

fn section_card(ui: &mut egui::Ui, theme: &Theme, title: &str, content: impl FnOnce(&mut egui::Ui)) {
    theme::components::card(theme, theme.palette.panel_alt, |_| {})
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.strong(title);
            ui.add_space(6.0);
            ui.separator();
            ui.add_space(6.0);
            content(ui);
        });
}

pub fn run_desktop_app(bridge: RuntimeBridge) -> Result<(), eframe::Error> {
    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_inner_size([1200.0, 800.0])
            .with_min_inner_size([900.0, 600.0])
            .with_title("Strata"),
        ..Default::default()
    };

    eframe::run_native(
        "Strata",
        options,
        Box::new(move |_cc| Ok(Box::new(StrataDesktopApp::new(bridge)))),
    )
}