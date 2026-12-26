//! Acces au Kraken : reglages par HID, images par WinUSB. Protocole etabli d'apres liquidctl (GPL-3.0-or-later).
use crate::curve::*;
use std::ffi::c_void;
pub type Res<T> = Result<T, String>;
type Handle = *mut c_void;

/// Appareils connus. Un produit NZXT absent de cette liste ne recoit jamais de commande.
const MODELS: [(u16, &str, Family); 8] = [
    (0x300E, "Kraken 2023", Family::K23), (0x300C, "Kraken Elite 2023", Family::K23), (0x3012, "Kraken Elite 2024", Family::K23), (0x3014, "Kraken Plus 2024", Family::K23),
    (0x3008, "Kraken Z53, Z63 ou Z73", Family::Z3), (0x2007, "Kraken X53, X63 ou X73", Family::X3), (0x2014, "Kraken X53, X63 ou X73", Family::X3), (0x170E, "Kraken X42, X52, X62 ou X72", Family::X2),
];
const NZXT: u16 = 0x1E71;
fn missing(seen: &[(u16, u16, String)]) -> String {
    if seen.iter().any(|d| (d.0, d.1) == (NZXT, 0x1715)) { return "Le Kraken M22 ne permet pas de régler la pompe ni les ventilateurs".into(); }
    if seen.iter().any(|d| (d.0, d.1) == (0x2433, 0xB200)) { return "Ce watercooling Asetek (Kraken X31, X41, X61 par exemple) n'est pas pris en charge".into(); }
    match seen.iter().find(|d| d.0 == NZXT && d.2.to_lowercase().contains("kraken")) {
        Some(d) => format!("Modèle encore inconnu : {} ({:04X}). Signalez ce code sur GitHub", d.2, d.1),
        None => "Aucun Kraken détecté. Vérifiez son câble USB".into(),
    }
}
/// Echanges HID, separes pour pouvoir essayer chaque modele sans le posseder.
trait Hid: Send { fn send(&self, b: &[u8]) -> Res<()>; fn recv(&self, b: &mut [u8], ms: i32) -> Res<usize>; }
impl Hid for hidapi::HidDevice {
    fn send(&self, b: &[u8]) -> Res<()> { self.write(b).map(|_| ()).map_err(|_| "Le Kraken ne répond plus".into()) }
    fn recv(&self, b: &mut [u8], ms: i32) -> Res<usize> { self.read_timeout(b, ms).map_err(|_| "Le Kraken ne répond plus".into()) }
}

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

pub struct Cooler { hid: Box<dyn Hid>, usb: Option<Usb>, pid: u16, pub family: Family, pub name: &'static str, pub firmware: [u8; 3], fresh: bool }
impl Cooler {
    pub fn open() -> Res<Self> {
        let api = hidapi::HidApi::new().map_err(|e| e.to_string())?;
        let seen: Vec<_> = api.device_list().map(|d| (d.vendor_id(), d.product_id(), d.product_string().unwrap_or("").to_string())).collect();
        let (pid, name, family) = MODELS.into_iter().find(|m| seen.iter().any(|d| (d.0, d.1) == (NZXT, m.0))).ok_or_else(|| missing(&seen))?;
        let hid = api.open(NZXT, pid).map_err(|_| "Le Kraken est utilisé par un autre logiciel")?;
        Self::with(Box::new(hid), pid, name, family)
    }
    fn with(hid: Box<dyn Hid>, pid: u16, name: &'static str, family: Family) -> Res<Self> {
        let mut c = Cooler { hid, usb: None, pid, family, name, firmware: [0; 3], fresh: true };
        if family == Family::X2 {
            let m = c.wait(4, 2000)?;
            c.firmware = [m[0xB], m[0xD], m[0xE]];
            // Les anciennes versions n'enregistrent pas de courbe : sans Givre, plus rien ne regulerait.
            if m[0xB] < 3 { return Err("Ce Kraken a un micrologiciel trop ancien. Mettez-le à jour avec NZXT CAM".into()); }
        } else {
            let m = c.ask(&[0x10, 1], [0x11, 1])?;
            c.firmware = [m[0x11], m[0x12], m[0x13]];
        }
        // Les X3 n'envoient leurs mesures qu'une fois mis en route. Aucune vitesse n'est modifiee.
        if family == Family::X3 && c.status().is_err() { c.start()?; }
        Ok(c)
    }
    fn put(&self, d: &[u8]) -> Res<()> {
        let mut b = [0u8; 65];
        b[..d.len()].copy_from_slice(d);
        self.hid.send(&b[..if self.family == Family::X2 { 65 } else { 64 }])
    }
    /// Commande sans reponse attendue. L'appareil perd une commande qui suit la precedente de trop pres,
    /// une courbe de pompe comprise : la pause est donc obligatoire.
    fn write(&self, d: &[u8]) -> Res<()> { self.put(d)?; std::thread::sleep(Duration::from_millis(if self.family == Family::X2 { 15 } else { 60 })); Ok(()) }
    fn drain(&self) -> Res<()> { let mut b = [0u8; 64]; while self.hid.recv(&mut b, 0)? > 0 {} Ok(()) }
    fn until(&self, ms: u64, good: impl Fn(&[u8]) -> bool) -> Res<Option<[u8; 64]>> {
        let mut b = [0u8; 64];
        let end = Instant::now() + Duration::from_millis(ms);
        while let Some(left) = end.checked_duration_since(Instant::now()) {
            let n = self.hid.recv(&mut b, left.as_millis() as i32)?;
            if n > 0 && good(&b) { return Ok(Some(b)); }
        }
        Ok(None)
    }
    /// Prochaine mesure envoyee d'office par l'appareil.
    fn wait(&self, first: u8, ms: u64) -> Res<[u8; 64]> { self.drain()?; self.until(ms, |b| b[0] == first)?.ok_or("Le Kraken ne répond pas".into()) }
    /// Commande avec reponse, renvoyee si elle s'est perdue. Les mesures envoyees d'office par l'appareil sont ignorees.
    fn ask(&self, d: &[u8], want: [u8; 2]) -> Res<[u8; 64]> {
        for _ in 0..3 {
            self.drain()?;
            self.put(d)?;
            if let Some(b) = self.until(400, |b| b[..2] == want)? { return Ok(b); }
        }
        Err("Le Kraken ne répond pas".into())
    }
    /// Lecture seule.
    pub fn status(&self) -> Res<Status> {
        let m = match self.family { Family::X2 => self.wait(4, 1500)?, Family::X3 => self.wait(0x75, 1500)?, _ => self.ask(&[0x74, 1], [0x75, 1])? };
        Status::parse(self.family, &m).ok_or("Réponse du Kraken illisible".into())
    }
    pub fn start(&self) -> Res<()> { if self.family == Family::X2 { return Ok(()); } self.write(&[0x70, 2, 1, 0xB8, 1])?; self.write(&[0x70, 1]) }
    /// Les courbes passent toujours par `commands`, qui impose les minimums de securite.
    pub fn curves(&self, pump: &Curve, fan: &Curve) -> Res<()> { self.family.commands(pump, fan).iter().try_for_each(|c| self.write(c)) }
    pub fn full(&self) -> Res<()> { self.curves(&[100; 9], &[100; 9]) }

    /// L'ecran n'est dessine que sur le modele et le micrologiciel dont l'envoi direct est documente :
    /// les autres enregistrent chaque image, ce qui n'est pas fait pour une mise a jour continue.
    pub fn can_draw(&self) -> bool { self.pid == 0x300E && self.firmware[0] == 2 }
    pub fn brightness(&self, percent: u8, turns: u8) -> Res<()> { if !self.family.has_screen() { return Ok(()); } self.write(&[0x30, 2, 1, percent.min(100), 0, 0, 1, turns % 4]) }
    /// Affichage du liquide gere par l'appareil lui-meme.
    pub fn native(&mut self) -> Res<()> { self.usb = None; self.fresh = true; if !self.family.has_screen() { return Ok(()); } self.ask(&[0x38, 1, 2, 0], [0x39, 1]).map(|_| ()) }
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
    assert_eq!((t(&same), t(&up), t(&end)), ((Some(70), Some(63)), (Some(85), Some(80)), (Some(70), Some(63))));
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;
    use std::sync::{Arc, Mutex};
    /// Faux Kraken : retient ce qu'il recoit et repond comme le vrai.
    #[derive(Clone)]
    struct Fake { family: Family, on: Arc<Mutex<bool>>, got: Arc<Mutex<Vec<Vec<u8>>>>, out: Arc<Mutex<VecDeque<[u8; 64]>>>, old: bool }
    impl Fake {
        fn new(family: Family, on: bool) -> Self { Fake { family, on: Arc::new(Mutex::new(on)), got: Default::default(), out: Default::default(), old: false } }
        fn orders(&self) -> Vec<Vec<u8>> { self.got.lock().unwrap().iter().filter(|c| c[0] == 0x72 || c[..2] == [2, 0x4D]).cloned().collect() }
        fn status(&self, k: u8) -> [u8; 64] { let mut m = [0; 64]; m[0] = 0x75; m[1] = k; m[15] = 31; m[17] = 0xD0; m[18] = 7; m[19] = 70; m[23] = 0xB0; m[24] = 4; m[25] = 63; m }
    }
    impl Hid for Fake {
        fn send(&self, b: &[u8]) -> Res<()> {
            assert_eq!(b.len(), if self.family == Family::X2 { 65 } else { 64 });
            self.got.lock().unwrap().push(b.to_vec());
            let mut m = [0u8; 64];
            match b[..2] { [0x10, 1] => { m[0] = 0x11; m[1] = 1; m[0x11] = 2; } [0x74, 1] if self.family != Family::X3 => m = self.status(1), [0x38, 1] => { m[0] = 0x39; m[1] = 1; } [0x70, 1] => { *self.on.lock().unwrap() = true; return Ok(()); } _ => return Ok(()) }
            self.out.lock().unwrap().push_back(m); Ok(())
        }
        fn recv(&self, b: &mut [u8], ms: i32) -> Res<usize> {
            if let Some(m) = self.out.lock().unwrap().pop_front() { b.copy_from_slice(&m); return Ok(64); }
            if ms > 0 && *self.on.lock().unwrap() {
                if self.family == Family::X3 { b.copy_from_slice(&self.status(2)); return Ok(64); }
                if self.family == Family::X2 { let mut m = [0u8; 64]; m[..7].copy_from_slice(&[4, 31, 0, 4, 0xB0, 7, 0xD0]); m[0xB] = if self.old { 2 } else { 6 }; b.copy_from_slice(&m); return Ok(64); }
            }
            std::thread::sleep(Duration::from_millis(ms.min(20) as u64)); Ok(0)
        }
    }
    fn open(f: &Fake) -> Res<Cooler> { let m = MODELS.into_iter().find(|m| m.2 == f.family).unwrap(); Cooler::with(Box::new(f.clone()), m.0, m.1, m.2) }
    #[test]
    fn every_generation_is_read_without_changing_any_speed() {
        for fam in [Family::X2, Family::X3, Family::Z3, Family::K23] {
            let f = Fake::new(fam, true);
            let s = open(&f).unwrap().status().unwrap();
            assert_eq!((s.liquid, s.pump_rpm, s.fan_rpm), (Some(31.0), 2000, (fam != Family::X3).then_some(1200)), "{fam:?}");
            assert!(f.orders().is_empty(), "{fam:?}");
        }
    }
    #[test]
    fn x3_is_woken_up_when_it_sends_nothing() {
        let f = Fake::new(Family::X3, false);
        assert_eq!(open(&f).unwrap().status().unwrap().pump_rpm, 2000);
        assert!(f.orders().is_empty());
    }
    #[test]
    fn curves_reach_each_generation() {
        for (fam, n) in [(Family::X2, 72), (Family::X3, 1), (Family::Z3, 2), (Family::K23, 2)] {
            let f = Fake::new(fam, true);
            open(&f).unwrap().curves(&[70; 9], &[50; 9]).unwrap();
            assert_eq!(f.orders().len(), n, "{fam:?}");
        }
    }
    #[test]
    fn models_without_a_screen_receive_no_screen_command() {
        for fam in [Family::X2, Family::X3] {
            let f = Fake::new(fam, true);
            let mut c = open(&f).unwrap();
            c.brightness(50, 1).unwrap(); c.native().unwrap();
            assert!(!c.can_draw() && f.got.lock().unwrap().iter().all(|m| m[0] != 0x30 && m[0] != 0x38));
        }
    }
    #[test]
    fn x2_firmware_without_stored_curves_is_refused() {
        let f = Fake { old: true, ..Fake::new(Family::X2, true) };
        assert!(open(&f).err().unwrap().contains("NZXT CAM"));
        assert!(f.orders().is_empty());
    }
    #[test]
    fn unsupported_devices_are_explained() {
        let d = |v, p, n: &str| vec![(v, p, n.to_string())];
        assert!(missing(&d(NZXT, 0x1715, "")).contains("M22"));
        assert!(missing(&d(0x2433, 0xB200, "")).contains("X61"));
        assert!(missing(&d(NZXT, 0x3099, "NZXT Kraken Nouveau")).contains("3099"));
        assert!(missing(&d(NZXT, 0x2011, "NZXT RGB Controller")).contains("Aucun"));
    }
}
