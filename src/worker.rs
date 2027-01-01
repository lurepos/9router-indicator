use crate::api::NineRouterClient;
use crate::config::AppConfig;
use crate::models::{AccountQuota, DashboardSnapshot};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant};
use tokio::sync::mpsc as tokio_mpsc;

/// Throttle background quota polling to avoid upstream rate limits (matches 9router's 60s default).
const QUOTA_REFRESH_INTERVAL: Duration = Duration::from_secs(60);

#[derive(Debug)]
pub enum WorkerCommand {
    UpdateConfig(AppConfig),
    RefreshNow,
    Login { password: String },
    Logout,
}

#[derive(Debug)]
pub enum WorkerEvent {
    Snapshot(DashboardSnapshot),
    Toast { message: String, is_error: bool },
}

pub struct WorkerHandle {
    cmd_tx: tokio_mpsc::UnboundedSender<WorkerCommand>,
    pub evt_rx: Receiver<WorkerEvent>,
}

impl WorkerHandle {
    pub fn spawn(initial_config: AppConfig, repaint_ctx: egui::Context) -> Self {
        let (cmd_tx, mut cmd_rx) = tokio_mpsc::unbounded_channel::<WorkerCommand>();
        let (evt_tx, evt_rx): (Sender<WorkerEvent>, Receiver<WorkerEvent>) = mpsc::channel();

        thread::spawn(move || {
            let rt = tokio::runtime::Builder::new_multi_thread()
                .worker_threads(2)
                .enable_all()
                .build()
                .expect("Failed to start Tokio runtime");

            rt.block_on(async move {
                let mut config = initial_config.normalized();
                let mut client = NineRouterClient::new(&config.endpoint).ok();
                let mut cached_quotas: Vec<AccountQuota> = Vec::new();
                let mut cached_quotas_updated: Option<String> = None;
                let mut last_quota_fetch: Option<Instant> = None;

                // Auto-login if a password was saved locally.
                if let (Some(c), Some(pw)) = (&client, &config.remembered_password) {
                    if !pw.is_empty() {
                        let _ = c.login(pw).await;
                    }
                }

                // Initial fetch immediately on startup (usage + quotas).
                if let Some(c) = &client {
                    let snap = c
                        .fetch_snapshot(
                            &config.usage_period,
                            true,
                            false,
                            &cached_quotas,
                            &cached_quotas_updated,
                        )
                        .await;
                    cached_quotas = snap.quotas.clone();
                    cached_quotas_updated = snap.quotas_updated.clone();
                    last_quota_fetch = Some(Instant::now());
                    let _ = evt_tx.send(WorkerEvent::Snapshot(snap));
                    repaint_ctx.request_repaint();
                }

                let mut interval =
                    tokio::time::interval(Duration::from_secs(config.poll_interval_secs.max(2)));
                interval.tick().await;

                loop {
                    tokio::select! {
                        _ = interval.tick() => {
                            if let Some(c) = &client {
                                let due_quota = last_quota_fetch
                                    .is_none_or(|t| t.elapsed() >= QUOTA_REFRESH_INTERVAL);
                                let snap = c
                                    .fetch_snapshot(
                                        &config.usage_period,
                                        due_quota,
                                        false,
                                        &cached_quotas,
                                        &cached_quotas_updated,
                                    )
                                    .await;
                                if due_quota && snap.online && snap.authenticated {
                                    cached_quotas = snap.quotas.clone();
                                    cached_quotas_updated = snap.quotas_updated.clone();
                                    last_quota_fetch = Some(Instant::now());
                                }
                                let _ = evt_tx.send(WorkerEvent::Snapshot(snap));
                                repaint_ctx.request_repaint();
                            }
                        }
                        maybe_cmd = cmd_rx.recv() => {
                            let Some(cmd) = maybe_cmd else {
                                break;
                            };

                            let (should_refresh, force_quotas) = handle_command(
                                cmd,
                                &mut config,
                                &mut client,
                                &mut interval,
                                &mut cached_quotas,
                                &mut cached_quotas_updated,
                                &evt_tx,
                            ).await;

                            if should_refresh {
                                if let Some(c) = &client {
                                    let snap = c
                                        .fetch_snapshot(
                                            &config.usage_period,
                                            true,
                                            force_quotas,
                                            &cached_quotas,
                                            &cached_quotas_updated,
                                        )
                                        .await;
                                    if snap.online && snap.authenticated {
                                        cached_quotas = snap.quotas.clone();
                                        cached_quotas_updated = snap.quotas_updated.clone();
                                        last_quota_fetch = Some(Instant::now());
                                    }
                                    let _ = evt_tx.send(WorkerEvent::Snapshot(snap));
                                }
                            }
                            repaint_ctx.request_repaint();
                        }
                    }
                }
            });
        });

        Self { cmd_tx, evt_rx }
    }

    pub fn send(&self, cmd: WorkerCommand) {
        let _ = self.cmd_tx.send(cmd);
    }

    pub fn command_sender(&self) -> tokio_mpsc::UnboundedSender<WorkerCommand> {
        self.cmd_tx.clone()
    }
}

async fn handle_command(
    cmd: WorkerCommand,
    config: &mut AppConfig,
    client: &mut Option<NineRouterClient>,
    interval: &mut tokio::time::Interval,
    cached_quotas: &mut Vec<AccountQuota>,
    cached_quotas_updated: &mut Option<String>,
    evt_tx: &Sender<WorkerEvent>,
) -> (bool, bool) {
    match cmd {
        WorkerCommand::UpdateConfig(new_cfg) => {
            let new_cfg = new_cfg.normalized();
            let endpoint_changed = new_cfg.endpoint != config.endpoint;
            let poll_changed = new_cfg.poll_interval_secs != config.poll_interval_secs;
            *config = new_cfg;

            if endpoint_changed || client.is_none() {
                cached_quotas.clear();
                *cached_quotas_updated = None;
                match NineRouterClient::new(&config.endpoint) {
                    Ok(c) => {
                        if let Some(pw) = &config.remembered_password {
                            if !pw.is_empty() {
                                let _ = c.login(pw).await;
                            }
                        }
                        *client = Some(c);
                    }
                    Err(e) => {
                        send_toast(evt_tx, e, true);
                        return (false, false);
                    }
                }
            }
            if poll_changed {
                *interval =
                    tokio::time::interval(Duration::from_secs(config.poll_interval_secs.max(2)));
                interval.tick().await;
            }
            send_toast(evt_tx, "Configuration saved.", false);
            (true, true)
        }
        WorkerCommand::RefreshNow => (true, true),
        WorkerCommand::Login { password } => {
            let Some(c) = client.as_ref() else {
                send_toast(evt_tx, "HTTP client not initialized.", true);
                return (false, false);
            };
            match c.login(&password).await {
                Ok(_) => {
                    send_toast(evt_tx, "Signed in to 9router.", false);
                    (true, true)
                }
                Err(e) => {
                    send_toast(evt_tx, e, true);
                    (false, false)
                }
            }
        }
        WorkerCommand::Logout => {
            cached_quotas.clear();
            *cached_quotas_updated = None;
            if let Some(c) = client.as_ref() {
                match c.logout().await {
                    Ok(_) => send_toast(evt_tx, "Signed out.", false),
                    Err(e) => send_toast(evt_tx, e, true),
                }
            }
            (true, false)
        }
    }
}

fn send_toast(tx: &Sender<WorkerEvent>, message: impl Into<String>, is_error: bool) {
    let _ = tx.send(WorkerEvent::Toast {
        message: message.into(),
        is_error,
    });
}
