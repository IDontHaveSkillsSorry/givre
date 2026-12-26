//! Temperatures du processeur (PawnIO, facultatif) et de la carte graphique (NVIDIA). Lecture seule.
use std::ffi::{c_char, c_void};
type Handle = *mut c_void;
#[link(name = "kernel32")]
extern "system" {
    fn LoadLibraryExW(n: *const u16, f: Handle, flags: u32) -> Handle;
    fn GetProcAddress(m: Handle, n: *const c_char) -> *mut c_void;
}
#[cfg(amd)]
#[link(name = "kernel32")]
extern "system" {
    fn CreateMutexW(sa: *const c_void, own: i32, n: *const u16) -> Handle;
    fn WaitForSingleObject(h: Handle, ms: u32) -> u32;
    fn ReleaseMutex(h: Handle) -> i32;
}
#[link(name = "shell32")]
extern "system" { fn IsUserAnAdmin() -> i32; }
#[link(name = "kernel32")]
extern "system" { fn GetLocalTime(t: *mut [u16; 8]); }
pub fn clock() -> String { let mut t = [0u16; 8]; unsafe { GetLocalTime(&mut t) }; format!("{:02}:{:02}", t[4], t[5]) }
pub fn is_admin() -> bool { unsafe { IsUserAnAdmin() != 0 } }
pub fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }
unsafe fn lib(name: &str, flags: u32) -> Option<Handle> { let m = LoadLibraryExW(wide(name).as_ptr(), std::ptr::null_mut(), flags); (!m.is_null()).then_some(m) }
unsafe fn sym(m: Handle, n: &std::ffi::CStr) -> Option<*mut c_void> { let p = GetProcAddress(m, n.as_ptr()); (!p.is_null()).then_some(p) }

pub struct Gpu { dev: Handle, temp: unsafe extern "C" fn(Handle, u32, *mut u32) -> i32 }
unsafe impl Send for Gpu {}
impl Gpu {
    pub fn new() -> Option<Self> {
        unsafe {
            let m = lib("nvml.dll", 0x800)?;
            let init: unsafe extern "C" fn() -> i32 = std::mem::transmute(sym(m, c"nvmlInit_v2")?);
            let get: unsafe extern "C" fn(u32, *mut Handle) -> i32 = std::mem::transmute(sym(m, c"nvmlDeviceGetHandleByIndex_v2")?);
            let temp = std::mem::transmute::<*mut c_void, unsafe extern "C" fn(Handle, u32, *mut u32) -> i32>(sym(m, c"nvmlDeviceGetTemperature")?);
            let mut dev = std::ptr::null_mut();
            (init() == 0 && get(0, &mut dev) == 0).then_some(Gpu { dev, temp })
        }
    }
    pub fn read(&self) -> Option<f32> { let mut t = 0; (unsafe { (self.temp)(self.dev, 0, &mut t) } == 0 && t < 150).then_some(t as f32) }
}

/// Registre THM_TCON_CUR_TMP des Ryzen, en degres.
#[cfg_attr(not(amd), allow(dead_code))]
fn tctl(v: u32) -> Option<f32> {
    let t = (v >> 21) as f32 * 0.125 - if v & (1 << 19) != 0 || v >> 16 & 3 == 3 { 49.0 } else { 0.0 };
    (1.0..125.0).contains(&t).then_some(t)
}

#[cfg(not(amd))]
pub struct Cpu;
#[cfg(not(amd))]
impl Cpu {
    pub fn new() -> Result<Self, String> { Err("cette version a été compilée sans le module de température du processeur.".into()) }
    pub fn read(&self) -> Option<f32> { None }
}

#[cfg(amd)]
type Exec = unsafe extern "system" fn(Handle, *const c_char, *const u64, usize, *mut u64, usize, *mut usize) -> i32;
#[cfg(amd)]
pub struct Cpu { h: Handle, exec: Exec, mutex: Handle }
#[cfg(amd)]
unsafe impl Send for Cpu {}
#[cfg(amd)]
impl Cpu {
    /// Module officiel et signe de PawnIO, utilise uniquement pour lire un registre.
    pub fn new() -> Result<Self, String> {
        static MODULE: &[u8] = include_bytes!("AMDFamily17.bin");
        const DLL: &str = r"C:\Program Files\PawnIO\PawnIOLib.dll";
        if !std::path::Path::new(DLL).exists() { return Err("nécessite le pilote PawnIO (pawnio.eu).".into()); }
        if !is_admin() { return Err("nécessite les droits administrateur.".into()); }
        let go = || unsafe {
            let m = lib(DLL, 0x100 | 0x800)?;
            let open: unsafe extern "system" fn(*mut Handle) -> i32 = std::mem::transmute(sym(m, c"pawnio_open")?);
            let load: unsafe extern "system" fn(Handle, *const u8, usize) -> i32 = std::mem::transmute(sym(m, c"pawnio_load")?);
            let exec: Exec = std::mem::transmute(sym(m, c"pawnio_execute")?);
            let mutex = CreateMutexW(std::ptr::null(), 0, wide(r"Global\Access_PCI").as_ptr());
            let mut h = std::ptr::null_mut();
            (!mutex.is_null() && open(&mut h) == 0 && load(h, MODULE.as_ptr(), MODULE.len()) == 0).then_some(Cpu { h, exec, mutex })
        };
        go().ok_or("lecture refusée : ce processeur n'est peut-être pas pris en charge.".into())
    }
    pub fn read(&self) -> Option<f32> {
        unsafe {
            let w = WaitForSingleObject(self.mutex, 200);
            if w != 0 && w != 0x80 { return None; }
            let (mut o, mut n) = ([0u64; 1], 0);
            let r = (self.exec)(self.h, c"ioctl_read_smn".as_ptr(), [0x59800u64].as_ptr(), 1, o.as_mut_ptr(), 1, &mut n);
            ReleaseMutex(self.mutex);
            if r == 0 { tctl(o[0] as u32) } else { None }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ryzen_register_is_converted() {
        assert_eq!(tctl(400 << 21), Some(50.0));
        assert_eq!(tctl(792 << 21 | 1 << 19), Some(50.0)); // plage decalee de 49 degres
        assert_eq!(tctl(0), None);
    }
    #[test] #[ignore] fn my_gpu() { println!("GPU {:?}", Gpu::new().and_then(|g| g.read())); }
}
