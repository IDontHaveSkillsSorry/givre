//! Acces au Kraken : reglages par HID, images par WinUSB. Protocole etabli d'apres liquidctl (GPL-3.0-or-later).
use crate::curve::*;
use std::ffi::c_void;
pub type Res<T> = Result<T, String>;
type Handle = *mut c_void;

/// Memes commandes de refroidissement ; seul le premier a ete essaye.
const MODELS: [(u16, &str); 4] = [(0x300E, "Kraken 2023"), (0x300C, "Kraken Elite 2023"), (0x3012, "Kraken Elite 2024"), (0x3014, "Kraken Plus 2024")];

#[link(name = "kernel32")]
extern "system" {
    fn CreateFileW(n: *const u16, access: u32, share: u32, sa: *const c_void, mode: u32, flags: u32, t: Handle) -> Handle;
    fn CloseHandle(h: Handle) -> i32;
    fn CreateToolhelp32Snapshot(flags: u32, pid: u32) -> Handle;
    fn Process32FirstW(h: Handle, e: *mut ProcessEntry) -> i32;
    fn Process32NextW(h: Handle, e: *mut ProcessEntry) -> i32;
}
#[link(name = "winusb")]
extern "system" {
    fn WinUsb_Initialize(f: Handle, h: *mut Handle) -> i32;
    fn WinUsb_Free(h: Handle) -> i32;
    fn WinUsb_SetPipePolicy(h: Handle, pipe: u8, policy: u32, len: u32, v: *const u32) -> i32;
    fn WinUsb_WritePipe(h: Handle, pipe: u8, b: *const u8, len: u32, sent: *mut u32, o: *mut c_void) -> i32;
}
#[repr(C)]
struct ProcessEntry { size: u32, usage: u32, pid: u32, heap: usize, module: u32, threads: u32, parent: u32, pri: i32, flags: u32, exe: [u16; 260] }

/// NZXT CAM et Givre ne doivent jamais commander l'appareil en meme temps.
pub fn cam_is_running() -> bool {
    unsafe {
        let h = CreateToolhelp32Snapshot(2, 0);
        if h as isize == -1 { return false; }
        let mut e: ProcessEntry = std::mem::zeroed();
        e.size = std::mem::size_of::<ProcessEntry>() as u32;
        let mut ok = Process32FirstW(h, &mut e) != 0;
        let mut found = false;
        while ok && !found {
            let n = e.exe.iter().position(|c| *c == 0).unwrap_or(260);
            found = String::from_utf16_lossy(&e.exe[..n]).eq_ignore_ascii_case("NZXT CAM.exe");
            ok = Process32NextW(h, &mut e) != 0;
        }
        CloseHandle(h);
        found
    }
}

use std::time::{Duration, Instant};

struct Usb { file: Handle, h: Handle }
unsafe impl Send for Usb {}
impl Drop for Usb { fn drop(&mut self) { unsafe { WinUsb_Free(self.h); CloseHandle(self.file); } } }
impl Usb {
    fn open(pid: u16) -> Res<Self> {
        let base = format!(r"SYSTEM\CurrentControlSet\Enum\USB\VID_1E71&PID_{pid:04X}&MI_00");
        let root = winreg::RegKey::predef(winreg::enums::HKEY_LOCAL_MACHINE).open_subkey(&base).map_err(|_| "écran introuvable")?;
        for inst in root.enum_keys().flatten() {
            let Ok(k) = root.open_subkey(format!(r"{inst}\Device Parameters")) else { continue };
            let Ok(guids) = k.get_value::<Vec<String>, _>("DeviceInterfaceGUIDs") else { continue };
            let Some(guid) = guids.first() else { continue };
            let path: Vec<u16> = format!(r"\\?\usb#vid_1e71&pid_{pid:04x}&mi_00#{}#{guid}", inst.to_lowercase()).encode_utf16().chain([0]).collect();
            unsafe {
                let file = CreateFileW(path.as_ptr(), 0xC000_0000, 3, std::ptr::null(), 3, 0x4000_0000, std::ptr::null_mut());
                if file as isize == -1 { continue; }
                let mut h = std::ptr::null_mut();
                if WinUsb_Initialize(file, &mut h) == 0 { CloseHandle(file); continue; }
                WinUsb_SetPipePolicy(h, 2, 3, 4, &1500);
                return Ok(Usb { file, h });
            }
        }
        Err("écran inaccessible".into())
    }
    fn write(&self, b: &[u8]) -> Res<()> {
        let mut n = 0;
        let ok = unsafe { WinUsb_WritePipe(self.h, 2, b.as_ptr(), b.len() as u32, &mut n, std::ptr::null_mut()) };
        if ok != 0 && n as usize == b.len() { Ok(()) } else { Err("l'écran ne répond pas".into()) }
    }
}

pub struct Cooler { hid: hidapi::HidDevice, usb: Option<Usb>, pid: u16, pub name: &'static str, pub firmware: [u8; 3], fresh: bool }
impl Cooler {
    pub fn open() -> Res<Self> {
        let api = hidapi::HidApi::new().map_err(|e| e.to_string())?;
        let (pid, name) = MODELS.into_iter().find(|m| api.device_list().any(|d| d.vendor_id() == 0x1E71 && d.product_id() == m.0)).ok_or("Aucun Kraken compatible trouvé.")?;
        let hid = api.open(0x1E71, pid).map_err(|_| "Le Kraken est utilisé par un autre logiciel.")?;
        let mut c = Cooler { hid, usb: None, pid, name, firmware: [0; 3], fresh: true };
        let m = c.ask(&[0x10, 1], [0x11, 1])?;
        c.firmware = [m[0x11], m[0x12], m[0x13]];
        Ok(c)
    }
    fn put(&self, d: &[u8]) -> Res<()> {
        let mut b = [0u8; 64];
        b[..d.len()].copy_from_slice(d);
        self.hid.write(&b).map(|_| ()).map_err(|_| "Le Kraken ne répond plus".to_string())
    }
    /// Commande sans reponse attendue. L'appareil perd une commande qui suit la precedente de trop pres,
    /// une courbe de pompe comprise : la pause est donc obligatoire.
    fn write(&self, d: &[u8]) -> Res<()> { self.put(d)?; std::thread::sleep(Duration::from_millis(60)); Ok(()) }
    /// Commande avec reponse, renvoyee si elle s'est perdue. Les mesures envoyees d'office par l'appareil sont ignorees.
    fn ask(&self, d: &[u8], want: [u8; 2]) -> Res<[u8; 64]> {
        let mut b = [0u8; 64];
        for _ in 0..3 {
            while self.hid.read_timeout(&mut b, 0).map_err(|_| "Le Kraken ne répond plus")? > 0 {}
            self.put(d)?;
            let end = Instant::now() + Duration::from_millis(400);
            while let Some(left) = end.checked_duration_since(Instant::now()) {
                let n = self.hid.read_timeout(&mut b, left.as_millis() as i32).map_err(|_| "Le Kraken ne répond plus")?;
                if n > 0 && b[..2] == want { return Ok(b); }
            }
        }
        Err("Le Kraken ne répond pas".into())
    }
    /// Lecture seule.
    pub fn status(&self) -> Res<Status> { Status::parse(&self.ask(&[0x74, 1], [0x75, 1])?).ok_or("Réponse du Kraken illisible.".into()) }
    pub fn start(&self) -> Res<()> { self.write(&[0x70, 2, 1, 0xB8, 1])?; self.write(&[0x70, 1]) }
    /// Les courbes passent toujours par `packet`, qui impose les minimums de securite.
    pub fn curves(&self, pump: &Curve, fan: &Curve) -> Res<()> {
        self.write(&packet(Channel::Pump, pump))?;
        self.write(&packet(Channel::Fan, fan))
    }
    pub fn full(&self) -> Res<()> { self.curves(&[100; 9], &[100; 9]) }

    /// L'ecran n'est dessine que sur le modele et le micrologiciel dont l'envoi direct est documente :
    /// les autres enregistrent chaque image, ce qui n'est pas fait pour une mise a jour continue.
    pub fn can_draw(&self) -> bool { self.pid == 0x300E && self.firmware[0] == 2 }
    pub fn brightness(&self, percent: u8, turns: u8) -> Res<()> { self.write(&[0x30, 2, 1, percent.min(100), 0, 0, 1, turns % 4]) }
    /// Affichage du liquide gere par l'appareil lui-meme.
    pub fn native(&mut self) -> Res<()> { self.usb = None; self.fresh = true; self.ask(&[0x38, 1, 2, 0], [0x39, 1]).map(|_| ()) }
    pub fn image(&mut self, f: &[u8]) -> Res<()> {
        if !self.can_draw() || f.len() != crate::screen::FRAME { return Err("affichage non pris en charge sur ce modèle".into()); }
        if self.usb.is_none() { self.usb = Some(Usb::open(self.pid)?); }
        // Apres une mise en route, la premiere image doit etre envoyee deux fois.
        for _ in 0..if self.fresh { 2 } else { 1 } {
            self.ask(&[0x36, 1, 0, 1, 6], [0x37, 1])?;
            let mut head = vec![0x12, 0xFA, 0x01, 0xE8, 0xAB, 0xCD, 0xEF, 0x98, 0x76, 0x54, 0x32, 0x10, 6, 0, 0, 0];
            head.extend((f.len() as u32).to_le_bytes());
            let sent = { let u = self.usb.as_ref().unwrap(); u.write(&head).and_then(|_| u.write(f)) };
            let end = self.ask(&[0x36, 2], [0x37, 2]);
            if let Err(e) = sent.and(end.map(|_| ())) { self.usb = None; self.fresh = true; return Err(e); }
        }
        self.fresh = false;
        Ok(())
    }
}

/// Essai sur l'appareil : uniquement vers des vitesses plus elevees, puis retour aux courbes de l'utilisateur.
#[cfg(test)] #[test] #[ignore]
fn live_cooling() {
    let wait = |s| std::thread::sleep(std::time::Duration::from_secs(s));
    let (cfg, _) = crate::config::read_cam().unwrap();
    assert!(!cam_is_running());
    let c = Cooler::open().unwrap();
    println!("{} {:?} depart {:?}", c.name, c.firmware, c.status().unwrap());
    c.start().unwrap();
    c.curves(&cfg.pump, &cfg.fan).unwrap(); wait(4);
    let same = c.status(); println!("memes courbes {same:?}");
    c.curves(&[85; 9], &[80; 9]).unwrap(); wait(6);
    let up = c.status(); println!("85 / 80 {up:?}");
    let back = c.curves(&cfg.pump, &cfg.fan); wait(6);
    back.unwrap();
    let end = c.status(); println!("retour {end:?}");
    let t = |s: &Res<Status>| s.as_ref().map(|s| (s.pump_duty, s.fan_duty)).unwrap();
    assert_eq!((t(&same), t(&up), t(&end)), ((70, 63), (85, 80), (70, 63)));
}
#[cfg(test)] #[test] #[ignore]
fn live_screen() {
    let (cfg, _) = crate::config::read_cam().unwrap();
    let mut c = Cooler::open().unwrap();
    let p = crate::screen::Painter::new();
    let t = std::time::Instant::now();
    for i in 0..10 { c.image(&crate::screen::rotate(&p.draw(&cfg.screen, &crate::screen::Values { cpu: Some(40.0 + i as f32), gpu: Some(38.0), ..Default::default() }), cfg.screen.rotation)).unwrap(); }
    println!("10 images en {:?}", t.elapsed());
    println!("{:?}", c.status());
}
#[cfg(test)] #[test] #[ignore]
fn live_native() { let mut c = Cooler::open().unwrap(); c.brightness(80, 1).unwrap(); c.native().unwrap(); println!("{:?}", c.status()); }
/// Reproduit l'enchainement exact de l'application apres l'acceptation.
#[cfg(test)] #[test] #[ignore]
fn live_first_image() {
    let (cfg, _) = crate::config::read_cam().unwrap();
    let p = crate::screen::Painter::new();
    let mut bad = 0;
    for n in 0..4 {
        let mut c = Cooler::open().unwrap();
        c.status().unwrap(); c.start().unwrap(); c.curves(&cfg.pump, &cfg.fan).unwrap();
        let t = std::time::Instant::now();
        let b = c.brightness(cfg.screen.brightness, 0);
        let f = p.draw(&cfg.screen, &crate::screen::Values { cpu: Some(40.0 + n as f32), gpu: Some(38.0), ..Default::default() });
        let i = c.image(&crate::screen::rotate(&f, cfg.screen.rotation));
        println!("{n} luminosite {b:?} image {i:?} {:?}", t.elapsed());
        bad += (b.is_err() || i.is_err()) as u32;
    }
    assert_eq!(bad, 0);
}
/// Un envoi coupe en route (application fermee de force) ne doit pas bloquer le suivant.
#[cfg(test)] #[test] #[ignore]
fn live_interrupted_image() {
    let (cfg, _) = crate::config::read_cam().unwrap();
    let f = crate::screen::rotate(&crate::screen::Painter::new().draw(&cfg.screen, &Default::default()), cfg.screen.rotation);
    let mut bad = 0;
    for cut in 0..3 {
        {
            let mut c = Cooler::open().unwrap();
            c.image(&f).unwrap();
            c.ask(&[0x36, 1, 0, 1, 6], [0x37, 1]).unwrap();
            let mut head = vec![0x12, 0xFA, 0x01, 0xE8, 0xAB, 0xCD, 0xEF, 0x98, 0x76, 0x54, 0x32, 0x10, 6, 0, 0, 0];
            head.extend((f.len() as u32).to_le_bytes());
            if cut > 0 { c.usb.as_ref().unwrap().write(&head).unwrap(); }
            if cut > 1 { c.usb.as_ref().unwrap().write(&f[..51200]).unwrap(); }
        }
        let mut c = Cooler::open().unwrap();
        for k in 0..3 { let r = c.image(&f); println!("coupure {cut} essai {k} {r:?}"); if k == 0 && r.is_err() { bad += 1 } }
    }
    assert_eq!(bad, 0);
}
/// Changer luminosite, orientation ou affichage juste avant une image ne doit pas la faire echouer.
#[cfg(test)] #[test] #[ignore]
fn live_image_after_changes() {
    let (cfg, _) = crate::config::read_cam().unwrap();
    let f = crate::screen::rotate(&crate::screen::Painter::new().draw(&cfg.screen, &Default::default()), cfg.screen.rotation);
    let mut bad = 0;
    for _ in 0..5 { for (name, bri, turn, native) in [("luminosite", 50, 0, false), ("retour", 100, 0, false), ("orientation", 100, 1, false), ("retour", 100, 0, false), ("origine", 100, 0, true), ("origine puis luminosite", 60, 0, true), ("fin", 100, 0, false)] {
        let mut c = Cooler::open().unwrap();
        c.start().unwrap(); c.curves(&cfg.pump, &cfg.fan).unwrap();
        if native { println!("natif {:?}", c.native()); }
        c.brightness(bri, turn).unwrap();
        let t = std::time::Instant::now();
        let r = c.image(&f); println!("{name} {r:?} {:?}", t.elapsed()); bad += r.is_err() as u32;
    } }
    assert_eq!(bad, 0);
}
