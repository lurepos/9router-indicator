use crate::config::AppConfig;
use crate::models::{AccountQuota, ConnectionState, DashboardSnapshot, RecentRequest};
use crate::theme;
use crate::tray::{compute_flyout_position, hide_flyout_now, TrayController};
use crate::worker::{WorkerCommand, WorkerEvent, WorkerHandle};
use eframe::egui::{self, CornerRadius, Margin, RichText, Stroke, Ui};
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

pub const POPUP_W: f32 = 400.0;
pub const POPUP_H: f32 = 540.0;

struct Toast {
    message: String,
    is_error: bool,
    expires_at: Instant,
}

pub struct NineRouterApp {
    config: AppConfig,
    snapshot: DashboardSnapshot,
    worker: WorkerHandle,
    tray: Option<TrayController>,
    hwnd: Option<isize>,
    show_settings: bool,
    toast: Option<Toast>,

    // Settings form state
    endpoint_input: String,
    poll_interval_input: u64,
    usage_period_input: String,
    remember_password_input: bool,
    password_input: String,
}

impl NineRouterApp {
    pub fn new(cc: &eframe::CreationContext<'_>, config: AppConfig) -> Self {
        theme::apply(&cc.egui_ctx);

        let worker = WorkerHandle::spawn(config.clone(), cc.egui_ctx.clone());
        let hwnd = extract_hwnd(cc);

        let tray = match TrayController::new(
            hwnd,
            POPUP_W,
            POPUP_H,
            cc.egui_ctx.clone(),
            worker.command_sender(),
            config.dashboard_url(),
        ) {
            Ok(t) => Some(t),
            Err(e) => {
                eprintln!("Tray icon disabled: {e}");
                None
            }
        };

        // True system-tray-only app: start hidden (unless tray failed to initialize).
        let start_visible = tray.is_none();
        if start_visible {
            let pos = compute_flyout_position(POPUP_W, POPUP_H, None);
            cc.egui_ctx
                .send_viewport_cmd(egui::ViewportCommand::OuterPosition(pos));
            cc.egui_ctx
                .send_viewport_cmd(egui::ViewportCommand::Visible(true));
        } else {
            cc.egui_ctx
                .send_viewport_cmd(egui::ViewportCommand::Visible(false));
        }

        let remember_pw = config
            .remembered_password
            .as_deref()
            .is_some_and(|s| !s.is_empty());
        let pw_input = config.remembered_password.clone().unwrap_or_default();

        Self {
            endpoint_input: config.endpoint.clone(),
            poll_interval_input: config.poll_interval_secs,
            usage_period_input: config.usage_period.clone(),
            remember_password_input: remember_pw,
            password_input: pw_input,
            config,
            snapshot: DashboardSnapshot::default(),
            worker,
            tray,
            hwnd,
            show_settings: false,
            toast: None,
        }
    }

    fn show_toast(&mut self, message: impl Into<String>, is_error: bool) {
        self.toast = Some(Toast {
            message: message.into(),
            is_error,
            expires_at: Instant::now() + Duration::from_secs(4),
        });
    }

    fn hide_popup(&mut self, ctx: &egui::Context) {
        if let Some(tray) = &self.tray {
            hide_flyout_now(self.hwnd, &tray.shared, ctx);
        } else {
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
        }
    }

    fn open_web_ui(&mut self) {
        let url = self.config.dashboard_url();
        if let Err(e) = webbrowser::open(&url) {
            self.show_toast(format!("Could not open browser: {e}"), true);
        }
    }

    fn open_quota_web_ui(&mut self) {
        let url = format!("{}/quota", self.config.dashboard_url());
        if let Err(e) = webbrowser::open(&url) {
            self.show_toast(format!("Could not open browser: {e}"), true);
        }
    }

    fn drain_worker_events(&mut self) {
        while let Ok(evt) = self.worker.evt_rx.try_recv() {
            match evt {
                WorkerEvent::Snapshot(snap) => {
                    self.snapshot = snap;
                    self.update_tray();
                }
                WorkerEvent::Toast { message, is_error } => {
                    self.show_toast(message, is_error);
                }
            }
        }
    }

    fn update_tray(&mut self) {
        let Some(tray) = &mut self.tray else { return };
        let state = self.snapshot.state();
        let (free_bars, total_bars) = self.snapshot.quota_summary();
        let summary = match state {
            ConnectionState::QuotaFree => format!("Quota free ({free_bars}/{total_bars})"),
            ConnectionState::QuotaDepleted => "All quotas depleted".to_string(),
            ConnectionState::AuthRequired => "Sign-in required".to_string(),
            ConnectionState::NoData => {
                if self.snapshot.online {
                    "No quota data".to_string()
                } else {
                    "Offline".to_string()
                }
            }
        };
        tray.update_status(state, &summary);
    }

    fn state_color(state: ConnectionState) -> egui::Color32 {
        match state {
            ConnectionState::QuotaFree => theme::SUCCESS,
            ConnectionState::QuotaDepleted => theme::DANGER,
            ConnectionState::AuthRequired => theme::INFO,
            ConnectionState::NoData => theme::TEXT_MUTED,
        }
    }

    fn state_label(&self, state: ConnectionState) -> &'static str {
        match state {
            ConnectionState::QuotaFree => "Quota OK",
            ConnectionState::QuotaDepleted => "Depleted",
            ConnectionState::AuthRequired => "Auth",
            ConnectionState::NoData => {
                if self.snapshot.online {
                    "No Quota"
                } else {
                    "Offline"
                }
            }
        }
    }

    fn render_header(&mut self, ui: &mut Ui) {
        let state = self.snapshot.state();

        ui.horizontal(|ui| {
            // Brand mark matching 9router orange (#e56a4a)
            egui::Frame::new()
                .fill(theme::tint(theme::BRAND_500, 42))
                .stroke(Stroke::new(1.0, theme::tint(theme::BRAND_500, 150)))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::symmetric(7, 3))
                .show(ui, |ui| {
                    ui.label(RichText::new("9R").color(theme::BRAND_400).strong().size(12.0));
                });

            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.horizontal(|ui| {
                    ui.label(RichText::new("9router").color(theme::TEXT_MAIN).strong().size(14.0));
                    if let Some(ver) = &self.snapshot.version {
                        if !ver.current_version.is_empty() {
                            let ver_text = if ver.has_update {
                                format!("v{} ↑", ver.current_version)
                            } else {
                                format!("v{}", ver.current_version)
                            };
                            let col = if ver.has_update {
                                theme::WARNING
                            } else {
                                theme::TEXT_SUBTLE
                            };
                            ui.label(RichText::new(ver_text).color(col).size(10.5));
                        }
                    }
                });
                ui.label(
                    RichText::new(
                        self.config
                            .endpoint
                            .trim_start_matches("http://")
                            .trim_start_matches("https://"),
                    )
                    .color(theme::TEXT_SUBTLE)
                    .size(10.0),
                );
            });

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let gear_label = if self.show_settings { "←" } else { "⚙" };
                let gear_tip = if self.show_settings {
                    "Back to Overview"
                } else {
                    "Settings"
                };
                if theme::ghost_button(ui, gear_label)
                    .on_hover_text(gear_tip)
                    .clicked()
                {
                    self.show_settings = !self.show_settings;
                }
                if theme::ghost_button(ui, "↻")
                    .on_hover_text("Refresh usage & quotas")
                    .clicked()
                {
                    self.worker.send(WorkerCommand::RefreshNow);
                }
                theme::status_pill(ui, self.state_label(state), Self::state_color(state));
            });
        });
    }

    fn render_overview(&mut self, ui: &mut Ui) {
        if let Some(err) = self.snapshot.last_error.clone() {
            let need_auth = self.snapshot.state() == ConnectionState::AuthRequired;
            let color = if need_auth { theme::INFO } else { theme::DANGER };
            theme::alert_banner(ui, &err, color, |ui| {
                if need_auth && theme::ghost_button(ui, "Sign In").clicked() {
                    self.show_settings = true;
                }
            });
            ui.add_space(6.0);
        }

        // ─── USAGE SECTION ───────────────────────────────────────────────────
        ui.horizontal(|ui| {
            ui.label(RichText::new("USAGE").color(theme::TEXT_SUBTLE).size(10.0).strong());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    RichText::new(format!("Period: {}", self.config.usage_period))
                        .color(theme::TEXT_SUBTLE)
                        .size(10.0),
                );
            });
        });

        if let Some(usage) = &self.snapshot.usage {
            let total_tokens = usage.total_prompt_tokens + usage.total_completion_tokens;
            ui.columns(2, |cols| {
                theme::kpi_tile(
                    &mut cols[0],
                    "Requests",
                    &usage.total_requests.to_string(),
                    theme::INFO,
                );
                theme::kpi_tile(
                    &mut cols[1],
                    "Tokens",
                    &format_tokens(total_tokens),
                    theme::SUCCESS,
                );
            });
            ui.add_space(4.0);
            ui.columns(2, |cols| {
                theme::kpi_tile(
                    &mut cols[0],
                    "Est. Cost",
                    &format!("${:.4}", usage.total_cost),
                    theme::BRAND_400,
                );
                theme::kpi_tile(
                    &mut cols[1],
                    "Active Now",
                    &usage.active_requests.len().to_string(),
                    theme::WARNING,
                );
            });

            if !usage.error_provider.is_empty() {
                ui.add_space(5.0);
                theme::alert_banner(
                    ui,
                    &format!("Recent error on provider: {}", usage.error_provider),
                    theme::WARNING,
                    |_| {},
                );
            }
        } else if self.snapshot.online && self.snapshot.authenticated {
            theme::sub_card(ui, |ui| {
                ui.label(
                    RichText::new("Loading usage metrics...")
                        .color(theme::TEXT_MUTED)
                        .size(11.5),
                );
            });
        } else if !self.snapshot.online {
            theme::sub_card(ui, |ui| {
                ui.label(
                    RichText::new("Cannot reach 9router instance. Check endpoint in Settings (⚙).")
                        .color(theme::TEXT_MUTED)
                        .size(11.5),
                );
            });
        }

        // ─── RECENT REQUESTS SECTION (/dashboard/usage) ──────────────────────
        ui.add_space(10.0);
        render_recent_requests_section(ui, &self.snapshot);

        // ─── QUOTAS SECTION (/dashboard/quota) ───────────────────────────────
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new("QUOTAS").color(theme::TEXT_SUBTLE).size(10.0).strong());
            if let Some(ts) = &self.snapshot.quotas_updated {
                ui.label(RichText::new(format!("({ts})")).color(theme::TEXT_SUBTLE).size(9.5));
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .link(RichText::new("/quota ↗").color(theme::BRAND_400).size(10.0))
                    .clicked()
                {
                    self.open_quota_web_ui();
                }
            });
        });

        if self.snapshot.quotas.is_empty() {
            if self.snapshot.online && self.snapshot.authenticated {
                theme::sub_card(ui, |ui| {
                    ui.label(
                        RichText::new("No quota data available for connected accounts.")
                            .color(theme::TEXT_MUTED)
                            .size(11.0),
                    );
                });
            }
        } else {
            let quotas = self.snapshot.quotas.clone();
            for account in quotas {
                render_account_quota_card(ui, &account);
                ui.add_space(5.0);
            }
        }
    }

    fn render_settings(&mut self, ui: &mut Ui) {
        ui.label(RichText::new("CONNECTION").color(theme::TEXT_SUBTLE).size(10.0).strong());
        theme::card(ui, |ui| {
            ui.label(RichText::new("9router Endpoint URL").color(theme::TEXT_MUTED).size(11.0));
            ui.add(
                egui::TextEdit::singleline(&mut self.endpoint_input).desired_width(f32::INFINITY),
            );

            ui.horizontal(|ui| {
                ui.label(RichText::new("Poll (s):").color(theme::TEXT_MUTED).size(11.0));
                ui.add(egui::Slider::new(&mut self.poll_interval_input, 2..=120));
            });

            ui.horizontal(|ui| {
                ui.label(RichText::new("Period:").color(theme::TEXT_MUTED).size(11.0));
                egui::ComboBox::from_id_salt("usage_period_combo")
                    .selected_text(&self.usage_period_input)
                    .show_ui(ui, |ui| {
                        for p in ["today", "24h", "7d", "30d", "60d", "all"] {
                            ui.selectable_value(&mut self.usage_period_input, p.to_string(), p);
                        }
                    });
            });

            if theme::primary_button(ui, "Save & Reconnect").clicked() {
                let remembered_password =
                    if self.remember_password_input && !self.password_input.is_empty() {
                        Some(self.password_input.clone())
                    } else {
                        None
                    };
                let new_cfg = AppConfig {
                    endpoint: self.endpoint_input.clone(),
                    poll_interval_secs: self.poll_interval_input,
                    usage_period: self.usage_period_input.clone(),
                    minimize_to_tray: true,
                    start_minimized: true,
                    remembered_password,
                }
                .normalized();

                self.endpoint_input = new_cfg.endpoint.clone();
                match new_cfg.save() {
                    Ok(_) => {
                        if let Some(tray) = &self.tray {
                            tray.shared.set_dashboard_url(new_cfg.dashboard_url());
                        }
                        self.config = new_cfg.clone();
                        self.worker.send(WorkerCommand::UpdateConfig(new_cfg));
                        self.show_settings = false;
                    }
                    Err(e) => self.show_toast(e, true),
                }
            }
        });

        ui.add_space(8.0);
        ui.label(
            RichText::new("AUTHENTICATION")
                .color(theme::TEXT_SUBTLE)
                .size(10.0)
                .strong(),
        );
        theme::card(ui, |ui| {
            let auth_text = if self.snapshot.authenticated {
                "Authenticated"
            } else if self.snapshot.auth_required {
                "Sign-in required"
            } else {
                "Not connected"
            };
            ui.label(
                RichText::new(format!("Session: {auth_text}"))
                    .color(theme::TEXT_MUTED)
                    .size(11.0),
            );
            ui.add(
                egui::TextEdit::singleline(&mut self.password_input)
                    .password(true)
                    .hint_text("Dashboard password")
                    .desired_width(f32::INFINITY),
            );
            ui.checkbox(
                &mut self.remember_password_input,
                RichText::new("Remember locally (plain config.json)").size(11.0),
            );
            ui.horizontal(|ui| {
                if theme::primary_button(ui, "Sign In").clicked() {
                    self.worker.send(WorkerCommand::Login {
                        password: self.password_input.clone(),
                    });
                }
                if theme::ghost_button(ui, "Sign Out").clicked() {
                    self.worker.send(WorkerCommand::Logout);
                }
            });
        });
    }

    fn render_footer(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            let updated = self
                .snapshot
                .last_updated
                .as_deref()
                .map(|t| format!("Updated {t}"))
                .unwrap_or_else(|| "Syncing...".to_string());
            ui.label(RichText::new(updated).color(theme::TEXT_SUBTLE).size(10.5));

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if theme::ghost_button(ui, "Quit").clicked() {
                    std::process::exit(0);
                }
                if theme::ghost_button(ui, "Web UI").clicked() {
                    self.open_web_ui();
                }
            });
        });
    }
}

fn render_recent_requests_section(ui: &mut Ui, snapshot: &DashboardSnapshot) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new("RECENT REQUESTS")
                .color(theme::TEXT_SUBTLE)
                .size(10.0)
                .strong(),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(
                RichText::new("In / Out · When")
                    .color(theme::TEXT_SUBTLE)
                    .size(9.5),
            );
        });
    });

    let requests: &[RecentRequest] = snapshot
        .usage
        .as_ref()
        .map(|u| u.recent_requests.as_slice())
        .unwrap_or(&[]);

    if requests.is_empty() {
        if snapshot.online && snapshot.authenticated {
            theme::sub_card(ui, |ui| {
                ui.label(
                    RichText::new("No requests yet.")
                        .color(theme::TEXT_MUTED)
                        .size(11.0),
                );
            });
        }
        return;
    }

    theme::card(ui, |ui| {
        egui::ScrollArea::vertical()
            .id_salt("recent_requests_scroll")
            .max_height(150.0)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                for (i, r) in requests.iter().enumerate() {
                    if i > 0 {
                        let sep_rect = ui.available_rect_before_wrap();
                        ui.painter().line_segment(
                            [
                                egui::pos2(sep_rect.left(), sep_rect.top()),
                                egui::pos2(sep_rect.right(), sep_rect.top()),
                            ],
                            Stroke::new(0.5, theme::BORDER_SUBTLE),
                        );
                        ui.add_space(3.0);
                    }

                    let dot_color = if r.is_ok() {
                        theme::SUCCESS
                    } else {
                        theme::DANGER
                    };
                    let status_label = if r.status.is_empty() {
                        "ok"
                    } else {
                        r.status.as_str()
                    };
                    let tooltip = if r.cached_tokens > 0 {
                        format!(
                            "{}\nProvider: {}\nIn: {} · Out: {} · Cached: {}\nStatus: {}",
                            r.model,
                            r.provider,
                            r.prompt_tokens,
                            r.completion_tokens,
                            r.cached_tokens,
                            status_label
                        )
                    } else {
                        format!(
                            "{}\nProvider: {}\nIn: {} · Out: {}\nStatus: {}",
                            r.model, r.provider, r.prompt_tokens, r.completion_tokens, status_label
                        )
                    };

                    let row = ui
                        .horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 5.0;
                            let (dot_rect, _) =
                                ui.allocate_exact_size(egui::vec2(6.0, 14.0), egui::Sense::hover());
                            ui.painter()
                                .circle_filled(dot_rect.center(), 2.8, dot_color);

                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.spacing_mut().item_spacing.x = 4.0;
                                    ui.label(
                                        RichText::new(r.time_ago())
                                            .color(theme::TEXT_MUTED)
                                            .size(9.5),
                                    );
                                    ui.label(
                                        RichText::new(format!(
                                            "{}↓",
                                            format_tokens(r.completion_tokens)
                                        ))
                                        .color(theme::SUCCESS)
                                        .size(10.0),
                                    );
                                    ui.label(
                                        RichText::new(format!(
                                            "{}↑",
                                            format_tokens(r.prompt_tokens)
                                        ))
                                        .color(theme::BRAND_400)
                                        .size(10.0),
                                    );

                                    ui.with_layout(
                                        egui::Layout::left_to_right(egui::Align::Center),
                                        |ui| {
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(&r.model)
                                                        .color(theme::TEXT_MAIN)
                                                        .monospace()
                                                        .size(10.0),
                                                )
                                                .truncate(),
                                            );
                                        },
                                    );
                                },
                            );
                        })
                        .response;

                    row.on_hover_text(tooltip);
                    ui.add_space(2.0);
                }
            });
    });
}

fn render_account_quota_card(ui: &mut Ui, account: &AccountQuota) {
    theme::card(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(&account.account_name)
                    .color(theme::TEXT_MAIN)
                    .strong()
                    .size(12.0),
            );
            ui.label(
                RichText::new(&account.provider)
                    .color(theme::TEXT_SUBTLE)
                    .size(10.0),
            );
            if let Some(plan) = &account.plan {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    egui::Frame::new()
                        .fill(theme::tint(theme::BRAND_500, 32))
                        .stroke(Stroke::new(1.0, theme::tint(theme::BRAND_500, 100)))
                        .corner_radius(CornerRadius::same(12))
                        .inner_margin(Margin::symmetric(6, 1))
                        .show(ui, |ui| {
                            ui.label(RichText::new(plan).color(theme::BRAND_400).size(9.5).strong());
                        });
                });
            }
        });

        if let Some(err) = &account.error {
            ui.label(RichText::new(err).color(theme::DANGER).size(10.5));
            return;
        }

        for (i, q) in account.quotas.iter().enumerate() {
            if i > 0 {
                ui.add_space(4.0);
            }
            let pct_color = theme::quota_color(q.remaining_pct);
            ui.horizontal(|ui| {
                ui.label(RichText::new(&q.label).color(theme::TEXT_MAIN).size(11.0));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let pct_text = if q.unlimited {
                        "∞".to_string()
                    } else {
                        format!("{:.0}%", q.remaining_pct)
                    };
                    ui.label(RichText::new(pct_text).color(pct_color).size(11.0).strong());
                });
            });

            theme::quota_bar(ui, q.remaining_pct, q.unlimited);

            let usage_detail = match (q.used, q.total) {
                (Some(u), Some(t)) if t > 0.0 => Some(format!("{} / {}", format_count(u), format_count(t))),
                _ => None,
            };
            let countdown = q.reset_countdown();
            if usage_detail.is_some() || countdown.is_some() {
                ui.horizontal(|ui| {
                    if let Some(detail) = usage_detail {
                        ui.label(RichText::new(detail).color(theme::TEXT_SUBTLE).size(9.5));
                    }
                    if let Some(cd) = countdown {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(RichText::new(cd).color(theme::TEXT_MUTED).size(9.5));
                        });
                    }
                });
            }
        }
    });
}

impl eframe::App for NineRouterApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.drain_worker_events();
        ctx.request_repaint_after(Duration::from_millis(250));

        // Never exit on accidental close; only Quit exits.
        if ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.hide_popup(ctx);
            return;
        }

        let visible = self
            .tray
            .as_ref()
            .map(|t| t.shared.visible.load(Ordering::SeqCst))
            .unwrap_or(true);
        if !visible {
            return;
        }

        // Escape hides the flyout (or closes settings first).
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            if self.show_settings {
                self.show_settings = false;
            } else {
                self.hide_popup(ctx);
            }
            return;
        }

        // Auto-hide when clicking outside the flyout (grace period avoids flicker on open).
        if let Some(tray) = &self.tray {
            let focused = ctx.input(|i| i.focused);
            if focused {
                tray.shared
                    .seen_focus_since_show
                    .store(true, Ordering::SeqCst);
            } else {
                let elapsed_ok = tray
                    .shared
                    .shown_at
                    .lock()
                    .ok()
                    .and_then(|g| *g)
                    .is_some_and(|t| t.elapsed() >= Duration::from_millis(400));
                if tray.shared.seen_focus_since_show.load(Ordering::SeqCst) && elapsed_ok {
                    self.hide_popup(ctx);
                    return;
                }
            }
        }

        if let Some(toast) = &self.toast {
            if Instant::now() >= toast.expires_at {
                self.toast = None;
            }
        }

        let outer_frame = egui::Frame::new()
            .fill(theme::BG)
            .stroke(Stroke::new(1.0, theme::BORDER))
            .corner_radius(CornerRadius::same(theme::RADIUS_MD));

        egui::TopBottomPanel::top("flyout_header")
            .frame(
                egui::Frame::new()
                    .fill(theme::BG_ALT)
                    .inner_margin(Margin::symmetric(12, 10))
                    .stroke(Stroke::new(1.0, theme::BORDER_SUBTLE)),
            )
            .show(ctx, |ui| {
                self.render_header(ui);
            });

        egui::TopBottomPanel::bottom("flyout_footer")
            .frame(
                egui::Frame::new()
                    .fill(theme::BG_ALT)
                    .inner_margin(Margin::symmetric(12, 7))
                    .stroke(Stroke::new(1.0, theme::BORDER_SUBTLE)),
            )
            .show(ctx, |ui| {
                if let Some(toast) = &self.toast {
                    let col = if toast.is_error {
                        theme::DANGER
                    } else {
                        theme::SUCCESS
                    };
                    theme::alert_banner(ui, &toast.message, col, |_| {});
                    ui.add_space(4.0);
                }
                self.render_footer(ui);
            });

        egui::CentralPanel::default()
            .frame(outer_frame.inner_margin(Margin::symmetric(12, 10)))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if self.show_settings {
                            self.render_settings(ui);
                        } else {
                            self.render_overview(ui);
                        }
                    });
            });
    }
}

fn extract_hwnd(cc: &eframe::CreationContext<'_>) -> Option<isize> {
    #[cfg(target_os = "windows")]
    {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        let handle = cc.window_handle().ok()?;
        match handle.as_raw() {
            RawWindowHandle::Win32(w) => Some(w.hwnd.get()),
            _ => None,
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = cc;
        None
    }
}

fn format_tokens(n: u64) -> String {
    if n >= 1_000_000 {
        format!("{:.2}M", n as f64 / 1_000_000.0)
    } else if n >= 1_000 {
        format!("{:.1}K", n as f64 / 1_000.0)
    } else {
        n.to_string()
    }
}

fn format_count(n: f64) -> String {
    if n.fract().abs() < 0.01 {
        format!("{}", n.round() as i64)
    } else {
        format!("{n:.1}")
    }
}
