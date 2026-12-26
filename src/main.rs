#![cfg_attr(not(test), windows_subsystem = "windows")]
// Givre, pilotage leger d'un watercooling. Copyright (C) 2026 IDontHaveSkillsSorry
// Logiciel libre sous licence GPL-3.0-or-later, fourni SANS AUCUNE GARANTIE. Voir LICENSE.
mod config;
mod curve;
mod device;
mod install;
mod screen;
mod temps;

use config::*;
use curve::*;
use device::{Cooler, Res};
use serde::Serialize;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, RunEvent, State, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

#[derive(Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct Live { link: &'static str, message: String, model: String, status: Option<Status>, cpu: Option<f32>, gpu: Option<f32>, cpu_note: String, screen_note: String, alarm: Option<&'static str>, no_fan: bool, no_screen: bool, no_draw: bool }
enum Msg { Changed, Quit }
struct Shared { config: Mutex<Config>, live: Mutex<Live>, frame: Mutex<Vec<u8>> }
struct App { shared: Arc<Shared>, tx: Sender<Msg>, join: Mutex<Option<std::thread::JoinHandle<()>>>, path: PathBuf, imported: Mutex<Option<Vec<String>>>, painter: Arc<Painter> }

fn alarm_key(a: Alarm) -> &'static str {
    match a { Alarm::TooHot => "hot", Alarm::PumpStopped => "pump", Alarm::Sensor => "sensor", Alarm::FanStopped => "fan", Alarm::Disobeys => "disobeys" }
}

/// Tant que l'avertissement n'est pas accepte, rien d'autre que des lectures n'est envoye.
struct Engine { shared: Arc<Shared>, app: AppHandle, cooler: Option<Cooler>, guard: Guard, applied: Option<Config>, drawn: Vec<u8>, retry_screen: Instant, gpu: Option<temps::Gpu>, cpu: Option<temps::Cpu>, painter: Arc<Painter> }
use screen::{Painter, Values};

fn values(l: &Live) -> Values {
    let s = l.status;
    Values { cpu: l.cpu, gpu: l.gpu, liquid: s.and_then(|s| s.liquid), pump: s.map(|s| s.pump_rpm as f32), fan: s.and_then(|s| s.fan_rpm).map(f32::from), clock: temps::clock() }
}
impl Engine {
    fn turn(&mut self, cfg: &Config) -> Res<Status> {
        if self.cooler.is_none() {
            let c = Cooler::open()?;
            self.applied = None;
            self.guard = Guard::default();
            {
                let mut l = self.shared.live.lock().unwrap();
                l.model = format!("{} ({}.{}.{})", c.name, c.firmware[0], c.firmware[1], c.firmware[2]);
                (l.no_fan, l.no_screen, l.no_draw) = (!c.family.has_fan(), !c.family.has_screen(), !c.can_draw());
            }
            self.cooler = Some(c);
        }
        let c = self.cooler.as_ref().unwrap();
        let s = c.status()?;
        if !cfg.accepted { return Ok(s); }
        let old = self.applied.as_ref();
        if old.is_none() { c.start()?; }
        if !self.guard.is_full() && old.is_none_or(|o| (o.pump, o.fan) != (cfg.pump, cfg.fan)) { c.curves(&cfg.pump, &cfg.fan)?; }
        match self.guard.check(&s, &cfg.pump, &cfg.fan) {
            Action::Full => c.full()?,
            Action::Reapply | Action::Resume => c.curves(&cfg.pump, &cfg.fan)?,
            Action::Nothing => {}
        }
        Ok(s)
    }
    fn screen(&mut self, cfg: &Config) {
        let native = cfg.screen.view == View::Native || self.shared.live.lock().unwrap().no_draw;
        let shown = if native { Screen { items: single(Source::Liquid, [143, 224, 240], [255; 3]), ..cfg.screen.clone() } } else { cfg.screen.clone() };
        let frame = self.painter.draw(&shown, &values(&self.shared.live.lock().unwrap()));
        *self.shared.frame.lock().unwrap() = frame.clone();
        let Some(c) = self.cooler.as_mut().filter(|_| cfg.accepted) else { return };
        let old = self.applied.as_ref().map(|a| &a.screen);
        let can_draw = c.can_draw();
        let mut go = || -> Res<()> {
            // L'image envoyee est deja tournee : l'orientation de l'appareil ne sert qu'a son propre affichage.
            let turn = |s: &Screen| if s.view == View::Native || !can_draw { s.rotation } else { 0 };
            if old.is_none_or(|o| (o.brightness, turn(o)) != (cfg.screen.brightness, turn(&cfg.screen))) { c.brightness(cfg.screen.brightness, turn(&cfg.screen))?; }
            if native || !c.can_draw() {
                if old.is_none_or(|o| o.view != cfg.screen.view) { c.native()?; }
                return Ok(());
            }
            let f = screen::rotate(&frame, cfg.screen.rotation);
            if f != self.drawn && Instant::now() >= self.retry_screen { c.image(&f)?; self.drawn = f; }
            Ok(())
        };
        let note = match go() {
            Ok(()) if c.family.has_screen() && !c.can_draw() => "Sur ce modèle, l'écran garde son affichage d'origine. La luminosité et l'orientation restent réglables.".into(),
            Ok(()) => String::new(),
            // Une panne d'ecran ne doit jamais gener le refroidissement.
            Err(e) => { self.drawn.clear(); self.retry_screen = Instant::now() + Duration::from_secs(10); format!("Écran : {e}.") }
        };
        self.shared.live.lock().unwrap().screen_note = note;
    }
    fn run(mut self, rx: Receiver<Msg>) {
        let mut tip = String::new();
        loop {
            let cfg = self.shared.config.lock().unwrap().clone();
            let cam = device::cam_is_running();
            let r = if cam { self.cooler = None; Err("NZXT CAM est ouvert.".to_string()) } else { self.turn(&cfg) };
            let used = |x| cfg.screen.view == View::Custom && cfg.screen.items.iter().any(|i| i.source == x);
            let open = self.app.get_webview_window("main").is_some();
            let gpu = if open || used(Source::Gpu) { self.gpu.as_ref().and_then(|g| g.read()) } else { None };
            let cpu = if open || used(Source::Cpu) { self.cpu.as_ref().and_then(|c| c.read()) } else { None };
            let status = r.as_ref().ok().copied();
            let alarm = if status.is_some() { self.guard.alarm.map(alarm_key) } else { None };
            let new = {
                let mut l = self.shared.live.lock().unwrap();
                let new = alarm.is_some() && l.alarm != alarm;
                (l.cpu, l.gpu, l.status, l.alarm) = (cpu, gpu, status, alarm);
                l.link = if cam { "cam" } else if status.is_some() { "ok" } else { "off" };
                l.message = r.as_ref().err().cloned().unwrap_or_default();
                new
            };
            if r.is_err() { self.cooler = None; self.drawn.clear(); }
            self.screen(&cfg);
            self.applied = status.filter(|_| cfg.accepted).map(|_| cfg);
            if new { show(&self.app); }
            let t = match status { Some(Status { liquid: Some(t), pump_rpm, .. }) => format!("Givre : liquide {t:.0} °C, pompe {} tr/min", pump_rpm / 100 * 100), _ => "Givre : Kraken non piloté".into() };
            if t != tip { if let Some(i) = self.app.tray_by_id("tray") { let _ = i.set_tooltip(Some(&t)); } tip = t; }
            let before = SystemTime::now();
            match rx.recv_timeout(Duration::from_secs(1)) {
                Ok(Msg::Changed) => { std::thread::sleep(Duration::from_millis(40)); }
                Ok(Msg::Quit) | Err(RecvTimeoutError::Disconnected) => {
                    // Les courbes restent dans l'appareil ; l'ecran ne doit pas rester fige sur une vieille valeur.
                    if let (Some(a), Some(c)) = (&self.applied, &mut self.cooler) { let _ = c.brightness(a.screen.brightness, a.screen.rotation); let _ = c.native(); }
                    return;
                }
                Err(RecvTimeoutError::Timeout) => {}
            }
            // Un ecart anormal signale une sortie de veille : l'appareil est repris de zero.
            if before.elapsed().unwrap_or_default() > Duration::from_secs(8) { self.cooler = None; self.drawn.clear(); }
        }
    }
}

impl App {
    fn save(&self) -> Res<()> {
        let b = serde_json::to_vec_pretty(&*self.shared.config.lock().unwrap()).map_err(|e| e.to_string())?;
        if let Some(p) = self.path.parent() { std::fs::create_dir_all(p).map_err(|e| e.to_string())?; }
        let tmp = self.path.with_extension("tmp");
        std::fs::write(&tmp, b).and_then(|_| std::fs::rename(&tmp, &self.path)).map_err(|e| e.to_string())
    }
    fn stop(&self) {
        let _ = self.tx.send(Msg::Quit);
        if let Some(j) = self.join.lock().unwrap().take() { let _ = j.join(); }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Snapshot { config: Config, live: Live, autostart: bool, admin: bool, imported: Option<Vec<String>>, screens: [Vec<Item>; 4], presets: [[Curve; 2]; 2], floors: [u8; 2], version: &'static str }
#[tauri::command]
fn snapshot(app: State<App>) -> Snapshot {
    Snapshot {
        config: app.shared.config.lock().unwrap().clone(), live: app.shared.live.lock().unwrap().clone(), autostart: install::autostart(), admin: temps::is_admin(),
        imported: app.imported.lock().unwrap().clone(), screens: [bars(Source::Cpu, Source::Gpu, [[120, 214, 235], [255, 176, 92]], [255; 3]), duo(Source::Cpu, Source::Gpu, [[120, 214, 235], [255, 176, 92]], [255; 3]), big(Source::Cpu, Source::Gpu, [255; 3]), single(Source::Liquid, [120, 214, 235], [255; 3])], presets: [[QUIET_PUMP, QUIET_FAN], [PERF_PUMP, PERF_FAN]], floors: [Channel::Pump.floor(), Channel::Fan.floor()], version: env!("CARGO_PKG_VERSION"),
    }
}
#[tauri::command]
fn live(app: State<App>) -> Live { app.shared.live.lock().unwrap().clone() }
#[tauri::command]
fn frame(app: State<App>) -> tauri::ipc::Response { tauri::ipc::Response::new(app.shared.frame.lock().unwrap().clone()) }
/// Apercu immediat pendant l'edition, sans attendre le moteur ni toucher au Kraken.
#[tauri::command]
fn preview(app: State<App>, screen: Screen) -> tauri::ipc::Response {
    let s = Config { screen, ..Default::default() }.sane().screen;
    let v = values(&app.shared.live.lock().unwrap());
    tauri::ipc::Response::new(app.painter.draw(&s, &v))
}
#[tauri::command]
fn boxes(app: State<App>, screen: Screen) -> Vec<[f32; 4]> { let v = values(&app.shared.live.lock().unwrap()); app.painter.boxes(&screen, &v) }
#[tauri::command]
fn fit(app: State<App>, item: Item) -> f32 { let v = values(&app.shared.live.lock().unwrap()); app.painter.fit(&item, &v) }
/// Rend la configuration retenue, apres application des minimums de securite.
#[tauri::command]
fn update(app: State<App>, config: Config, save: bool) -> Res<Config> {
    let c = config.sane();
    *app.shared.config.lock().unwrap() = c.clone();
    let _ = app.tx.send(Msg::Changed);
    if save { app.save()?; }
    Ok(c)
}
#[tauri::command]
fn import(app: State<App>) -> Res<Vec<String>> {
    let (mut c, notes) = read_cam()?;
    { let mut old = app.shared.config.lock().unwrap(); c.accepted = old.accepted; *old = c; }
    let _ = app.tx.send(Msg::Changed);
    app.save()?;
    Ok(notes)
}
#[tauri::command]
async fn set_autostart(handle: AppHandle, on: bool) -> Res<()> {
    let user = format!(r"{}\{}", std::env::var("USERDOMAIN").unwrap_or_default(), std::env::var("USERNAME").unwrap_or_default());
    let args = if on { format!("--install \"{user}\" {}", std::process::id()) } else { "--uninstall".into() };
    if install::elevated(&args, true)? != 0 { return Err("l'opération a échoué".into()); }
    let here = std::env::current_exe().unwrap_or_default().to_string_lossy().to_lowercase();
    // La copie installee prend le relais.
    if on && !here.ends_with(r"\givre\givre.exe") { quit(&handle); }
    Ok(())
}
#[tauri::command]
async fn elevate(handle: AppHandle) -> Res<()> { install::elevated(&format!("--after {}", std::process::id()), false)?; quit(&handle); Ok(()) }
#[tauri::command]
fn startup_settings() { install::open("ms-settings:startupapps") }
#[tauri::command]
fn ready(window: WebviewWindow) { let _ = window.show(); let _ = window.set_focus(); }

fn quit(app: &AppHandle) { app.state::<App>().stop(); app.exit(0); }
fn show(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") { let _ = w.unminimize(); let _ = w.show(); let _ = w.set_focus(); return; }
    let app = app.clone();
    std::thread::spawn(move || {
        let _ = WebviewWindowBuilder::new(&app, "main", WebviewUrl::App("index.html".into()))
            .title("Givre").inner_size(1080.0, 720.0).min_inner_size(940.0, 640.0).decorations(false).center()
            .background_color(tauri::window::Color(14, 18, 20, 255)).visible(false).build();
    });
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let after = |n: &str| args.iter().position(|a| a == n).and_then(|i| args.get(i + 1));
    if let Some(user) = after("--install") {
        let parent = args.last().and_then(|p| p.parse().ok()).unwrap_or(0);
        std::process::exit(install::install(user, parent).is_err() as i32);
    }
    if args.iter().any(|a| a == "--uninstall") { std::process::exit(install::uninstall().is_err() as i32); }
    if let Some(pid) = after("--after").and_then(|p| p.parse().ok()) { install::wait_for(pid); }
    let hidden = args.iter().any(|a| a == "--hidden");
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| show(app)))
        .invoke_handler(tauri::generate_handler![snapshot, live, frame, preview, boxes, fit, update, import, set_autostart, elevate, startup_settings, ready])
        .setup(move |app| {
            let path = app.path().app_config_dir()?.join("config.json");
            let saved = std::fs::read(&path).ok().and_then(|b| serde_json::from_slice::<Config>(&b).ok());
            // Premier lancement : les reglages de NZXT CAM sont repris.
            let (config, imported) = match saved { Some(c) => (c.sane(), None), None => match read_cam() { Ok((c, n)) => (c, Some(n)), Err(_) => (Config::default(), None) } };
            let shared = Arc::new(Shared { config: Mutex::new(config), live: Mutex::new(Live { link: "off", ..Default::default() }), frame: Default::default() });
            let (tx, rx) = channel();
            let (cpu, note) = match temps::Cpu::new() { Ok(c) => (Some(c), String::new()), Err(e) => (None, format!("Température du processeur : {e}")) };
            shared.live.lock().unwrap().cpu_note = note;
            let open = MenuItem::with_id(app, "open", "Ouvrir Givre", true, None::<&str>)?;
            let leave = MenuItem::with_id(app, "quit", "Quitter", true, None::<&str>)?;
            TrayIconBuilder::with_id("tray").icon(app.default_window_icon().unwrap().clone()).tooltip("Givre").menu(&Menu::with_items(app, &[&open, &leave])?).show_menu_on_left_click(false)
                .on_menu_event(|app, e| if e.id() == "quit" { quit(app) } else { show(app) })
                .on_tray_icon_event(|t, e| if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e { show(t.app_handle()) })
                .build(app)?;
            let painter = Arc::new(Painter::new());
            let e = Engine { shared: shared.clone(), app: app.handle().clone(), cooler: None, guard: Guard::default(), applied: None, drawn: vec![], retry_screen: Instant::now(), gpu: temps::Gpu::new(), cpu, painter: painter.clone() };
            let join = std::thread::spawn(move || e.run(rx));
            app.manage(App { shared, tx, join: Mutex::new(Some(join)), path, imported: Mutex::new(imported), painter });
            if !hidden { show(app.handle()); }
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("demarrage impossible")
        .run(|_, e| if let RunEvent::ExitRequested { code: None, api, .. } = e { api.prevent_exit() });
}
