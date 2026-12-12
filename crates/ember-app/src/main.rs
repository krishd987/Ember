//! Ember desktop app: tray icon, background sensor loop + safety watchdog,
//! and the themed window (opened on demand, destroyed on close to stay light).

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod settings;
mod theme_service;

use ember_hw::aura::{AuraState, PowerZones};
use ember_hw::curve::{CurvePoint, FanCurve};
use ember_hw::{Fan, Hardware, PerfMode, Sensors};
use serde::Serialize;
use settings::Settings;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, RunEvent, State, WebviewUrl, WebviewWindowBuilder};

pub struct Paths {
    pub config_dir: PathBuf,
    pub wallpapers: PathBuf,
}

pub struct AppState {
    hw: Mutex<Hardware>,
    settings: Mutex<Settings>,
    paths: Paths,
    last: Mutex<Sensors>,
    quitting: AtomicBool,
}

type Shared<'a> = State<'a, Arc<AppState>>;

fn err<E: std::fmt::Display>(e: E) -> String {
    e.to_string()
}

impl AppState {
    fn save(&self) {
        let s = self.settings.lock().unwrap();
        s.save(&self.paths.config_dir);
    }
}

// ---------------------------------------------------------------- device & sensors

#[derive(Serialize)]
struct InfoPayload {
    device: ember_hw::DeviceInfo,
    can_write: bool,
    mode: PerfMode,
    aura: AuraState,
    zones: PowerZones,
    demo: bool,
    version: &'static str,
    keyboard: Option<ember_hw::keyboard::KeyboardLayout>,
    per_key: settings::PerKey,
}

#[tauri::command]
fn get_info(st: Shared) -> InfoPayload {
    let hw = st.hw.lock().unwrap();
    let s = st.settings.lock().unwrap();
    InfoPayload {
        device: hw.info(),
        can_write: hw.can_write(),
        mode: hw.mode(),
        aura: s.aura.clone(),
        zones: s.zones,
        demo: s.demo,
        version: env!("CARGO_PKG_VERSION"),
        keyboard: hw.keyboard_layout().cloned(),
        per_key: s.per_key.clone(),
    }
}

#[tauri::command]
fn get_sensors(st: Shared) -> Sensors {
    st.last.lock().unwrap().clone()
}

#[tauri::command]
fn set_mode(app: AppHandle, st: Shared, mode: PerfMode) -> Result<(), String> {
    st.hw.lock().unwrap().set_mode(mode).map_err(err)?;
    {
        let mut s = st.settings.lock().unwrap();
        s.mode = mode;
        s.curves.retain(|k, _| k.0 != mode);
    }
    st.save();
    refresh_tray(&app, mode);
    let _ = app.emit("mode", mode);
    Ok(())
}

#[derive(Serialize)]
struct CurvesPayload {
    mode: PerfMode,
    cpu: FanCurve,
    gpu: FanCurve,
    factory_cpu: FanCurve,
    factory_gpu: FanCurve,
    safety_from_c: u8,
    hard_limit_c: u8,
}

#[tauri::command]
fn get_curves(st: Shared) -> CurvesPayload {
    let hw = st.hw.lock().unwrap();
    let s = st.settings.lock().unwrap();
    let m = hw.mode();
    let pick = |f: Fan| s.curves.get(&(m, f)).cloned().unwrap_or_else(|| hw.current_curve(m, f));
    CurvesPayload {
        mode: m,
        cpu: pick(Fan::Cpu),
        gpu: pick(Fan::Gpu),
        factory_cpu: hw.factory_curve(m, Fan::Cpu),
        factory_gpu: hw.factory_curve(m, Fan::Gpu),
        safety_from_c: ember_hw::curve::SAFETY_FLOOR_FROM_C,
        hard_limit_c: ember_hw::curve::HARD_LIMIT_C,
    }
}

#[tauri::command]
fn set_curve(st: Shared, fan: Fan, points: Vec<CurvePoint>) -> Result<ember_hw::CurveWrite, String> {
    let pts: [CurvePoint; 8] = points.try_into().map_err(|_| "a fan curve needs exactly 8 points".to_string())?;
    let curve = FanCurve { points: pts };
    let mut hw = st.hw.lock().unwrap();
    let w = hw.set_curve(fan, &curve).map_err(err)?;
    let mode = hw.mode();
    drop(hw);
    st.settings.lock().unwrap().curves.insert((mode, fan), w.applied.clone());
    st.save();
    Ok(w)
}

#[tauri::command]
fn reset_curves(st: Shared) -> Result<(), String> {
    st.hw.lock().unwrap().reset_curves().map_err(err)?;
    let mode = st.hw.lock().unwrap().mode();
    st.settings.lock().unwrap().curves.retain(|k, _| k.0 != mode);
    st.save();
    Ok(())
}

#[tauri::command]
fn set_aura(st: Shared, aura: AuraState) -> Result<(), String> {
    st.hw.lock().unwrap().set_aura(&aura).map_err(err)?;
    {
        let mut s = st.settings.lock().unwrap();
        s.aura = aura;
        // Picking an effect turns per-key colours off; they stay saved.
        s.per_key.enabled = false;
    }
    st.save();
    Ok(())
}

/// Show painted key colours (enabled) or go back to the saved effect.
#[tauri::command]
fn set_per_key(st: Shared, per_key: settings::PerKey) -> Result<(), String> {
    {
        let mut hw = st.hw.lock().unwrap();
        if per_key.enabled {
            hw.set_per_key(per_key.base, &per_key.keys).map_err(err)?;
        } else {
            let aura = st.settings.lock().unwrap().aura.clone();
            hw.set_aura(&aura).map_err(err)?;
        }
    }
    st.settings.lock().unwrap().per_key = per_key;
    st.save();
    Ok(())
}

#[tauri::command]
fn set_power_zones(st: Shared, zones: PowerZones) -> Result<(), String> {
    st.hw.lock().unwrap().set_power_zones(&zones).map_err(err)?;
    st.settings.lock().unwrap().zones = zones;
    st.save();
    Ok(())
}

#[tauri::command]
fn set_demo(app: AppHandle, st: Shared, demo: bool) {
    let hw = ember_hw::open(demo);
    let mode = hw.mode();
    *st.hw.lock().unwrap() = hw;
    st.settings.lock().unwrap().demo = demo;
    st.save();
    refresh_tray(&app, mode);
}

// ---------------------------------------------------------------- themes & wallpapers

#[tauri::command]
fn list_themes(st: Shared) -> Vec<theme_service::ThemeCard> {
    theme_service::list(&st.settings.lock().unwrap())
}

#[tauri::command]
fn get_theme(st: Shared) -> theme_service::ThemePayload {
    theme_service::active(&st.settings.lock().unwrap(), &st.paths)
}

#[tauri::command]
fn set_theme(st: Shared, id: String) -> theme_service::ThemePayload {
    {
        let mut s = st.settings.lock().unwrap();
        s.theme_id = id;
        s.wallpaper = None;
    }
    st.save();
    get_theme(st)
}

#[tauri::command]
fn set_auto_theme(st: Shared, wallpaper: String) -> Result<theme_service::ThemePayload, String> {
    let path = theme_service::wallpaper_path(&st.settings.lock().unwrap(), &st.paths, &wallpaper)
        .ok_or("that wallpaper file is missing")?;
    {
        let mut s = st.settings.lock().unwrap();
        s.theme_id = "auto".into();
        s.auto_source = Some(path.to_string_lossy().into_owned());
        s.wallpaper = None;
    }
    st.save();
    Ok(get_theme(st))
}

#[tauri::command]
fn update_theme(st: Shared, patch: serde_json::Value) -> Result<theme_service::ThemePayload, String> {
    {
        let mut s = st.settings.lock().unwrap();
        theme_service::update(&mut s, patch)?;
    }
    st.save();
    Ok(get_theme(st))
}

#[tauri::command]
fn reset_theme(st: Shared) -> theme_service::ThemePayload {
    {
        let mut s = st.settings.lock().unwrap();
        let id = s.theme_id.clone();
        s.overrides.remove(&id);
    }
    st.save();
    get_theme(st)
}

#[tauri::command]
fn set_wallpaper(st: Shared, id: Option<String>) -> theme_service::ThemePayload {
    st.settings.lock().unwrap().wallpaper = id;
    st.save();
    get_theme(st)
}

#[tauri::command]
fn add_wallpapers(st: Shared, paths: Vec<String>) -> Result<theme_service::ThemePayload, String> {
    theme_service::import(&st.paths, &paths)?;
    Ok(get_theme(st))
}

#[tauri::command]
fn open_wallpaper_folder(st: Shared) -> Result<(), String> {
    let dir = &st.paths.wallpapers;
    std::fs::create_dir_all(dir).map_err(err)?;
    #[cfg(windows)]
    let cmd = "explorer";
    #[cfg(target_os = "macos")]
    let cmd = "open";
    #[cfg(all(unix, not(target_os = "macos")))]
    let cmd = "xdg-open";
    std::process::Command::new(cmd).arg(dir).spawn().map_err(err)?;
    Ok(())
}

#[tauri::command]
fn quit(app: AppHandle, st: Shared) {
    st.quitting.store(true, Ordering::SeqCst);
    app.exit(0);
}

// ---------------------------------------------------------------- window & tray

fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
        return;
    }
    // Fit the screen: a 17" 1080p panel at 125–150% scaling has less room
    // than 1320×840, and a window taller than the screen hides content.
    let (mut w, mut h) = (1320.0_f64, 840.0_f64);
    if let Ok(Some(m)) = app.primary_monitor() {
        let sf = m.scale_factor().max(1.0);
        let size = m.size();
        w = w.min(size.width as f64 / sf * 0.92);
        h = h.min(size.height as f64 / sf * 0.88);
    }
    let _ = WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
        .title("Ember")
        .inner_size(w, h)
        .min_inner_size(w.min(900.0), h.min(580.0))
        .decorations(false)
        .center()
        .visible(true)
        .build();
}

fn refresh_tray(app: &AppHandle, mode: PerfMode) {
    if let Some(menu) = app.try_state::<TrayMenu>() {
        let _ = menu.silent.set_checked(mode == PerfMode::Silent);
        let _ = menu.balanced.set_checked(mode == PerfMode::Balanced);
        let _ = menu.turbo.set_checked(mode == PerfMode::Turbo);
    }
}

struct TrayMenu {
    silent: CheckMenuItem<tauri::Wry>,
    balanced: CheckMenuItem<tauri::Wry>,
    turbo: CheckMenuItem<tauri::Wry>,
}

fn build_tray(app: &AppHandle, mode: PerfMode) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "open", "Open Ember", true, None::<&str>)?;
    let silent = CheckMenuItem::with_id(app, "silent", "Silent", true, mode == PerfMode::Silent, None::<&str>)?;
    let balanced = CheckMenuItem::with_id(app, "balanced", "Balanced", true, mode == PerfMode::Balanced, None::<&str>)?;
    let turbo = CheckMenuItem::with_id(app, "turbo", "Turbo", true, mode == PerfMode::Turbo, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit Ember", true, None::<&str>)?;
    let sep1 = PredefinedMenuItem::separator(app)?;
    let sep2 = PredefinedMenuItem::separator(app)?;
    let menu = Menu::with_items(app, &[&open, &sep1, &silent, &balanced, &turbo, &sep2, &quit])?;
    app.manage(TrayMenu { silent, balanced, turbo });
    let icon = tauri::image::Image::from_bytes(include_bytes!("../icons/tray.png"))?;
    TrayIconBuilder::with_id("ember")
        .icon(icon)
        .tooltip("Ember")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, e| {
            let st = app.state::<Arc<AppState>>();
            let mode = match e.id().as_ref() {
                "open" => return show_main(app),
                "quit" => {
                    st.quitting.store(true, Ordering::SeqCst);
                    return app.exit(0);
                }
                "silent" => PerfMode::Silent,
                "balanced" => PerfMode::Balanced,
                "turbo" => PerfMode::Turbo,
                _ => return,
            };
            let ok = st.hw.lock().unwrap().set_mode(mode).is_ok();
            if ok {
                st.settings.lock().unwrap().mode = mode;
                st.save();
                let _ = app.emit("mode", mode);
            }
            let current = st.hw.lock().unwrap().mode();
            refresh_tray(app, current);
        })
        .on_tray_icon_event(|tray, e| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                show_main(tray.app_handle());
            }
        })
        .build(app)?;
    Ok(())
}

/// Sample sensors once a second, run the watchdog, push updates to the window.
fn spawn_sensor_loop(app: AppHandle, st: Arc<AppState>) {
    std::thread::spawn(move || {
        let mut tick: u64 = 0;
        loop {
            let (sensors, restored, mode) = {
                let mut hw = st.hw.lock().unwrap();
                let s = hw.sensors();
                let restored = hw.watchdog_tick(&s);
                (s, restored, hw.mode())
            };
            if restored {
                st.settings.lock().unwrap().curves.clear();
                st.save();
                let _ = app.emit("watchdog", "Temperatures stayed at the limit, so Ember restored the factory fan curves.");
            }
            *st.last.lock().unwrap() = sensors.clone();
            let _ = app.emit("sensors", &sensors);
            if tick % 5 == 0 {
                if let Some(tray) = app.tray_by_id("ember") {
                    let t = |v: Option<f64>| v.map(|x| format!("{x:.0}°C")).unwrap_or_else(|| "–".into());
                    let tip = format!(
                        "Ember · {:?}\nCPU {}  ·  GPU {}",
                        mode,
                        t(sensors.cpu_temp_c),
                        t(sensors.gpu_temp_c)
                    );
                    let _ = tray.set_tooltip(Some(tip));
                }
            }
            tick += 1;
            std::thread::sleep(Duration::from_millis(1000));
        }
    });
}

/// Re-apply the user's saved mode, curves and lighting (what they expect after a reboot).
fn restore_saved(st: &AppState) {
    let s = st.settings.lock().unwrap().clone();
    let mut hw = st.hw.lock().unwrap();
    if !hw.can_write() {
        return;
    }
    let _ = hw.set_mode(s.mode);
    for f in [Fan::Cpu, Fan::Gpu] {
        if let Some(c) = s.curves.get(&(s.mode, f)) {
            let _ = hw.set_curve(f, c);
        }
    }
    let _ = hw.set_aura(&s.aura);
    let _ = hw.set_power_zones(&s.zones);
    if s.per_key.enabled {
        let _ = hw.set_per_key(s.per_key.base, &s.per_key.keys);
    }
}

fn main() {
    let start_hidden = std::env::args().any(|a| a == "--tray");
    tauri::Builder::default()
        .setup(move |app| {
            let config_dir = app.path().app_config_dir()?;
            let data_dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&config_dir)?;
            let wallpapers = data_dir.join("wallpapers");
            std::fs::create_dir_all(wallpapers.join("library"))?;
            let settings = Settings::load(&config_dir);
            let hw = ember_hw::open(settings.demo);
            let state = Arc::new(AppState {
                hw: Mutex::new(hw),
                settings: Mutex::new(settings),
                paths: Paths { config_dir, wallpapers },
                last: Mutex::new(Sensors::default()),
                quitting: AtomicBool::new(false),
            });
            restore_saved(&state);
            let mode = state.hw.lock().unwrap().mode();
            app.manage(state.clone());
            build_tray(app.handle(), mode)?;
            spawn_sensor_loop(app.handle().clone(), state);
            if !start_hidden {
                show_main(app.handle());
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_info,
            get_sensors,
            set_mode,
            get_curves,
            set_curve,
            reset_curves,
            set_aura,
            set_power_zones,
            set_per_key,
            set_demo,
            list_themes,
            get_theme,
            set_theme,
            set_auto_theme,
            update_theme,
            reset_theme,
            set_wallpaper,
            add_wallpapers,
            open_wallpaper_folder,
            quit
        ])
        .build(tauri::generate_context!())
        .expect("failed to start Ember")
        .run(|app, event| {
            // Closing the window keeps Ember in the tray; only Quit exits.
            if let RunEvent::ExitRequested { api, code, .. } = event {
                let quitting = app.state::<Arc<AppState>>().quitting.load(Ordering::SeqCst);
                if code.is_none() && !quitting {
                    api.prevent_exit();
                }
            }
        });
}
