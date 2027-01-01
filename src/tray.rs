use crate::models::ConnectionState;
use crate::worker::WorkerCommand;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;
use tokio::sync::mpsc::UnboundedSender;
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

/// Shared state updated synchronously by Win32 tray/menu event handlers,
/// even when the eframe window is hidden and `App::update()` is paused.
pub struct TraySharedState {
    pub visible: AtomicBool,
    pub shown_at: Mutex<Option<Instant>>,
    pub seen_focus_since_show: AtomicBool,
    pub dashboard_url: Mutex<String>,
}

impl TraySharedState {
    pub fn new(initial_dashboard_url: String) -> Arc<Self> {
        Arc::new(Self {
            visible: AtomicBool::new(false),
            shown_at: Mutex::new(None),
            seen_focus_since_show: AtomicBool::new(false),
            dashboard_url: Mutex::new(initial_dashboard_url),
        })
    }

    pub fn set_dashboard_url(&self, url: String) {
        if let Ok(mut guard) = self.dashboard_url.lock() {
            *guard = url;
        }
    }

    pub fn mark_shown(&self) {
        self.visible.store(true, Ordering::SeqCst);
        self.seen_focus_since_show.store(false, Ordering::SeqCst);
        if let Ok(mut guard) = self.shown_at.lock() {
            *guard = Some(Instant::now());
        }
    }

    pub fn mark_hidden(&self) {
        self.visible.store(false, Ordering::SeqCst);
        self.seen_focus_since_show.store(false, Ordering::SeqCst);
        if let Ok(mut guard) = self.shown_at.lock() {
            *guard = None;
        }
    }
}

pub struct TrayController {
    tray: TrayIcon,
    status_item: MenuItem,
    last_state: Option<ConnectionState>,
    last_tooltip: String,
    pub shared: Arc<TraySharedState>,
}

impl TrayController {
    pub fn new(
        hwnd: Option<isize>,
        popup_w: f32,
        popup_h: f32,
        egui_ctx: egui::Context,
        worker_tx: UnboundedSender<WorkerCommand>,
        initial_dashboard_url: String,
    ) -> Result<Self, String> {
        let menu = Menu::new();
        let status_item = MenuItem::new("9router: Connecting...", false, None);
        let toggle_item = MenuItem::new("Show / Hide Flyout", true, None);
        let refresh_item = MenuItem::new("Refresh Now", true, None);
        let open_web_item = MenuItem::new("Open Web UI in Browser", true, None);
        let quit_item = MenuItem::new("Quit", true, None);

        let toggle_id = toggle_item.id().clone();
        let refresh_id = refresh_item.id().clone();
        let open_web_id = open_web_item.id().clone();
        let quit_id = quit_item.id().clone();

        menu.append(&status_item)
            .and_then(|_| menu.append(&PredefinedMenuItem::separator()))
            .and_then(|_| menu.append(&toggle_item))
            .and_then(|_| menu.append(&refresh_item))
            .and_then(|_| menu.append(&open_web_item))
            .and_then(|_| menu.append(&PredefinedMenuItem::separator()))
            .and_then(|_| menu.append(&quit_item))
            .map_err(|e| format!("Failed to build tray menu: {e}"))?;

        let icon = build_status_icon(ConnectionState::NoData)?;
        let tray = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_tooltip("9router Indicator — Connecting...")
            .with_icon(icon)
            .with_menu_on_left_click(false)
            .build()
            .map_err(|e| format!("Failed to create Windows tray icon: {e}"))?;

        let shared = TraySharedState::new(initial_dashboard_url);

        // Register immediate event handlers. On Windows, winit keeps pumping Win32
        // messages even when the window is hidden, so these fire immediately even
        // when `eframe::App::update()` is paused!
        {
            let shared = Arc::clone(&shared);
            let ctx = egui_ctx.clone();
            let worker_tx = worker_tx.clone();
            MenuEvent::set_event_handler(Some(move |event: tray_icon::menu::MenuEvent| {
                if event.id == quit_id {
                    std::process::exit(0);
                } else if event.id == open_web_id {
                    if let Ok(url) = shared.dashboard_url.lock() {
                        let _ = webbrowser::open(&url);
                    }
                } else if event.id == refresh_id {
                    let _ = worker_tx.send(WorkerCommand::RefreshNow);
                    ctx.request_repaint();
                } else if event.id == toggle_id {
                    toggle_flyout(hwnd, popup_w, popup_h, None, &shared, &ctx);
                }
            }));
        }

        {
            let shared = Arc::clone(&shared);
            let ctx = egui_ctx;
            TrayIconEvent::set_event_handler(Some(move |event: TrayIconEvent| {
                if let TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    position,
                    ..
                } = event
                {
                    toggle_flyout(
                        hwnd,
                        popup_w,
                        popup_h,
                        Some((position.x, position.y)),
                        &shared,
                        &ctx,
                    );
                }
            }));
        }

        Ok(Self {
            tray,
            status_item,
            last_state: None,
            last_tooltip: String::new(),
            shared,
        })
    }

    pub fn update_status(&mut self, state: ConnectionState, summary: &str) {
        if self.last_state != Some(state) {
            if let Ok(icon) = build_status_icon(state) {
                let _ = self.tray.set_icon(Some(icon));
            }
            self.last_state = Some(state);
        }

        let label = format!("9router: {summary}");
        if self.last_tooltip != label {
            self.status_item.set_text(&label);
            let _ = self.tray.set_tooltip(Some(&label));
            self.last_tooltip = label;
        }
    }
}

fn toggle_flyout(
    hwnd: Option<isize>,
    popup_w: f32,
    popup_h: f32,
    anchor_phys: Option<(f64, f64)>,
    shared: &TraySharedState,
    ctx: &egui::Context,
) {
    let currently_visible = hwnd
        .map(is_window_visible_win32)
        .unwrap_or_else(|| shared.visible.load(Ordering::SeqCst));

    if currently_visible {
        shared.mark_hidden();
        if let Some(h) = hwnd {
            hide_flyout_win32(h);
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
    } else {
        shared.mark_shown();
        if let Some(h) = hwnd {
            show_flyout_win32(h, popup_w, popup_h, anchor_phys);
        } else {
            let pos = compute_flyout_position(popup_w, popup_h, anchor_phys);
            ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(pos));
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        }
        ctx.request_repaint();
    }
}

pub fn hide_flyout_now(hwnd: Option<isize>, shared: &TraySharedState, ctx: &egui::Context) {
    shared.mark_hidden();
    if let Some(h) = hwnd {
        hide_flyout_win32(h);
    }
    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
}

#[cfg(target_os = "windows")]
fn is_window_visible_win32(hwnd: isize) -> bool {
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::UI::WindowsAndMessaging::IsWindowVisible;
    unsafe { IsWindowVisible(hwnd as HWND) != 0 }
}

#[cfg(not(target_os = "windows"))]
fn is_window_visible_win32(_hwnd: isize) -> bool {
    false
}

#[cfg(target_os = "windows")]
fn hide_flyout_win32(hwnd: isize) {
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::UI::WindowsAndMessaging::{ShowWindow, SW_HIDE};
    unsafe {
        ShowWindow(hwnd as HWND, SW_HIDE);
    }
}

#[cfg(not(target_os = "windows"))]
fn hide_flyout_win32(_hwnd: isize) {}

#[cfg(target_os = "windows")]
fn show_flyout_win32(
    hwnd: isize,
    popup_w_logical: f32,
    popup_h_logical: f32,
    anchor_phys: Option<(f64, f64)>,
) {
    use windows_sys::Win32::Foundation::{HWND, RECT};
    use windows_sys::Win32::UI::HiDpi::GetDpiForSystem;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SetForegroundWindow, SetWindowPos, ShowWindow, SystemParametersInfoW, HWND_TOPMOST,
        SPI_GETWORKAREA, SWP_SHOWWINDOW, SW_SHOW,
    };

    let scale = unsafe {
        let dpi = GetDpiForSystem();
        if dpi > 0 {
            dpi as f32 / 96.0
        } else {
            1.0
        }
    };

    let w_phys = (popup_w_logical * scale).round() as i32;
    let h_phys = (popup_h_logical * scale).round() as i32;
    let margin_phys = (10.0 * scale).round() as i32;

    let mut work = RECT {
        left: 0,
        top: 0,
        right: (1920.0 * scale) as i32,
        bottom: (1040.0 * scale) as i32,
    };
    unsafe {
        SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut work as *mut RECT as *mut _, 0);
    }

    let mut x = work.right - w_phys - margin_phys;
    let y = work.bottom - h_phys - margin_phys;

    if let Some((ax, _ay)) = anchor_phys {
        x = ax.round() as i32 - w_phys / 2;
    }

    let min_x = work.left + margin_phys;
    let max_x = (work.right - w_phys - margin_phys).max(min_x);
    let min_y = work.top + margin_phys;
    let max_y = (work.bottom - h_phys - margin_phys).max(min_y);

    let clamped_x = x.clamp(min_x, max_x);
    let clamped_y = y.clamp(min_y, max_y);

    unsafe {
        let h = hwnd as HWND;
        SetWindowPos(
            h,
            HWND_TOPMOST,
            clamped_x,
            clamped_y,
            w_phys,
            h_phys,
            SWP_SHOWWINDOW,
        );
        ShowWindow(h, SW_SHOW);
        SetForegroundWindow(h);
    }
}

#[cfg(not(target_os = "windows"))]
fn show_flyout_win32(
    _hwnd: isize,
    _popup_w_logical: f32,
    _popup_h_logical: f32,
    _anchor_phys: Option<(f64, f64)>,
) {
}

/// Computes the top-left logical position for the compact flyout (fallback when no HWND).
#[cfg(target_os = "windows")]
pub fn compute_flyout_position(
    popup_w: f32,
    popup_h: f32,
    anchor_phys: Option<(f64, f64)>,
) -> egui::Pos2 {
    use windows_sys::Win32::Foundation::RECT;
    use windows_sys::Win32::UI::HiDpi::GetDpiForSystem;
    use windows_sys::Win32::UI::WindowsAndMessaging::{SystemParametersInfoW, SPI_GETWORKAREA};

    const MARGIN: f32 = 10.0;

    let scale = unsafe {
        let dpi = GetDpiForSystem();
        if dpi > 0 {
            dpi as f32 / 96.0
        } else {
            1.0
        }
    };

    let mut work = RECT {
        left: 0,
        top: 0,
        right: (1920.0 * scale) as i32,
        bottom: (1040.0 * scale) as i32,
    };
    unsafe {
        SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut work as *mut RECT as *mut _, 0);
    }

    let work_left = work.left as f32 / scale;
    let work_top = work.top as f32 / scale;
    let work_right = work.right as f32 / scale;
    let work_bottom = work.bottom as f32 / scale;

    let mut x = work_right - popup_w - MARGIN;
    let y = work_bottom - popup_h - MARGIN;

    if let Some((ax, _ay)) = anchor_phys {
        let anchor_x = ax as f32 / scale;
        x = anchor_x - popup_w * 0.5;
    }

    let clamped_x = x.clamp(
        work_left + MARGIN,
        (work_right - popup_w - MARGIN).max(work_left + MARGIN),
    );
    let clamped_y = y.clamp(
        work_top + MARGIN,
        (work_bottom - popup_h - MARGIN).max(work_top + MARGIN),
    );

    egui::pos2(clamped_x, clamped_y)
}

#[cfg(not(target_os = "windows"))]
pub fn compute_flyout_position(
    _popup_w: f32,
    _popup_h: f32,
    _anchor_phys: Option<(f64, f64)>,
) -> egui::Pos2 {
    egui::pos2(0.0, 0.0)
}

/// Anti-aliased 32x32 coverage mask of the official 9router "9" glyph (`assets/favicon.svg`).
const LOGO_GLYPH_ALPHA: &[u8; 32 * 32] = include_bytes!("../assets/tray_logo_alpha_32.bin");

/// Signed distance to a rounded square centered in `[0, size] x [0, size]`.
fn rounded_rect_sdf(x: f32, y: f32, size: f32, radius: f32) -> f32 {
    let half = size * 0.5;
    let qx = (x - half).abs() - (half - radius);
    let qy = (y - half).abs() - (half - radius);
    let outside = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
    let inside = qx.max(qy).min(0.0);
    outside + inside - radius
}

/// Generates a crisp 32x32 RGBA tray icon matching the official 9router favicon
/// (`assets/favicon.svg`: rounded square `rx=6` + bold white "9"), tinted with the
/// active `ConnectionState` gradient for clear visibility at 16x16.
fn build_status_icon(state: ConnectionState) -> Result<Icon, String> {
    const SIZE: u32 = 32;
    const RADIUS: f32 = 6.0;

    let (top, bot): ((u8, u8, u8), (u8, u8, u8)) = match state {
        ConnectionState::QuotaFree => ((34, 197, 94), (21, 128, 61)),      // Green: free quota available
        ConnectionState::QuotaDepleted => ((239, 68, 68), (185, 28, 28)),  // Red: all quotas depleted
        ConnectionState::AuthRequired => ((96, 165, 250), (37, 99, 235)),  // Blue: sign-in required
        ConnectionState::NoData => ((156, 163, 175), (107, 114, 128)),     // Gray: offline / no quota data
    };

    let size_f = SIZE as f32;
    let mut rgba = vec![0u8; (SIZE * SIZE * 4) as usize];

    for y in 0..SIZE {
        for x in 0..SIZE {
            let px = x as f32 + 0.5;
            let py = y as f32 + 0.5;
            let sdf = rounded_rect_sdf(px, py, size_f, RADIUS);
            // Smooth 1px anti-aliased edge on the rounded square.
            let bg_alpha = (0.5 - sdf).clamp(0.0, 1.0);
            if bg_alpha <= 0.0 {
                continue;
            }

            // Diagonal gradient (0,0) -> (32,32), matching favicon.svg <linearGradient>.
            let t = ((px + py) / (2.0 * size_f)).clamp(0.0, 1.0);
            let br = top.0 as f32 + (bot.0 as f32 - top.0 as f32) * t;
            let bg = top.1 as f32 + (bot.1 as f32 - top.1 as f32) * t;
            let bb = top.2 as f32 + (bot.2 as f32 - top.2 as f32) * t;

            // Blend crisp white "9" glyph over the rounded square gradient.
            let glyph_a = LOGO_GLYPH_ALPHA[(y * SIZE + x) as usize] as f32 / 255.0;
            let pr = br + (255.0 - br) * glyph_a;
            let pg = bg + (255.0 - bg) * glyph_a;
            let pb = bb + (255.0 - bb) * glyph_a;

            let idx = ((y * SIZE + x) * 4) as usize;
            rgba[idx] = pr.round().clamp(0.0, 255.0) as u8;
            rgba[idx + 1] = pg.round().clamp(0.0, 255.0) as u8;
            rgba[idx + 2] = pb.round().clamp(0.0, 255.0) as u8;
            rgba[idx + 3] = (bg_alpha * 255.0).round().clamp(0.0, 255.0) as u8;
        }
    }

    Icon::from_rgba(rgba, SIZE, SIZE).map_err(|e| format!("Failed to build icon: {e}"))
}
