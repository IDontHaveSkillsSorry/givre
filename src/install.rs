//! Demarrage avec Windows. La lecture du processeur demande des droits eleves : Givre est alors copie dans
//! Program Files, que seuls les administrateurs peuvent modifier, et lance par une tache planifiee.
use crate::temps::wide;
use std::ffi::c_void;
use std::path::PathBuf;
use std::process::Command;
type Res<T> = Result<T, String>;
#[repr(C)]
struct Exec { size: u32, mask: u32, hwnd: *mut c_void, verb: *const u16, file: *const u16, args: *const u16, dir: *const u16, show: i32, inst: *mut c_void, list: *mut c_void, class: *const u16, key: *mut c_void, hot: u32, icon: *mut c_void, process: *mut c_void }
#[link(name = "shell32")]
extern "system" {
    fn ShellExecuteExW(e: *mut Exec) -> i32;
    fn ShellExecuteW(w: *mut c_void, op: *const u16, file: *const u16, args: *const u16, dir: *const u16, show: i32) -> isize;
}
#[link(name = "kernel32")]
extern "system" {
    fn WaitForSingleObject(h: *mut c_void, ms: u32) -> u32;
    fn GetExitCodeProcess(h: *mut c_void, c: *mut u32) -> i32;
    fn CloseHandle(h: *mut c_void) -> i32;
    fn OpenProcess(access: u32, inherit: i32, pid: u32) -> *mut c_void;
}
pub fn wait_for(pid: u32) { unsafe { let h = OpenProcess(0x0010_0000, 0, pid); if !h.is_null() { WaitForSingleObject(h, 20_000); CloseHandle(h); } } }
pub fn open(what: &str) { unsafe { ShellExecuteW(std::ptr::null_mut(), wide("open").as_ptr(), wide(what).as_ptr(), std::ptr::null(), std::ptr::null(), 1); } }

/// Relance ce programme en administrateur avec ces arguments. Avec `wait`, rend son code de sortie.
pub fn elevated(args: &str, wait: bool) -> Res<u32> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let (verb, file, args) = (wide("runas"), wide(&exe.to_string_lossy()), wide(args));
    unsafe {
        let mut e: Exec = std::mem::zeroed();
        e.size = std::mem::size_of::<Exec>() as u32;
        e.mask = 0x40;
        (e.verb, e.file, e.args, e.show) = (verb.as_ptr(), file.as_ptr(), args.as_ptr(), 1);
        if ShellExecuteExW(&mut e) == 0 || e.process.is_null() { return Err("autorisation Windows refusée".into()); }
        let mut code = 0;
        if wait { WaitForSingleObject(e.process, 60_000); GetExitCodeProcess(e.process, &mut code); }
        CloseHandle(e.process);
        Ok(code)
    }
}
fn quiet(exe: &str, args: &[&str]) -> bool {
    use std::os::windows::process::CommandExt;
    let sys = PathBuf::from(std::env::var_os("WINDIR").unwrap_or(r"C:\Windows".into())).join("System32").join(exe);
    Command::new(sys).args(args).creation_flags(0x0800_0000).status().is_ok_and(|s| s.success())
}
fn task_file() -> PathBuf { PathBuf::from(std::env::var_os("WINDIR").unwrap_or(r"C:\Windows".into())).join(r"System32\Tasks\Givre") }
/// Un refus de lecture signifie que la tache existe.
pub fn autostart() -> bool { !matches!(task_file().try_exists(), Ok(false)) }
fn target() -> Res<PathBuf> { Ok(PathBuf::from(std::env::var_os("ProgramFiles").ok_or("Program Files introuvable")?).join(r"Givre\Givre.exe")) }
fn esc(s: &str) -> String { s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;") }
fn task_xml(user: &str, exe: &str) -> String {
    let (u, e) = (esc(user), esc(exe));
    format!(r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task"><RegistrationInfo><Description>Demarre Givre a l'ouverture de session.</Description></RegistrationInfo><Triggers><LogonTrigger><Enabled>true</Enabled><UserId>{u}</UserId></LogonTrigger></Triggers><Principals><Principal id="A"><UserId>{u}</UserId><LogonType>InteractiveToken</LogonType><RunLevel>HighestAvailable</RunLevel></Principal></Principals><Settings><MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy><DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries><StopIfGoingOnBatteries>false</StopIfGoingOnBatteries><ExecutionTimeLimit>PT0S</ExecutionTimeLimit><Priority>7</Priority></Settings><Actions Context="A"><Exec><Command>"{e}"</Command><Arguments>--hidden</Arguments></Exec></Actions></Task>"#)
}
/// Execute avec les droits eleves : copie, tache, puis lancement de la copie installee.
pub fn install(user: &str, parent: u32) -> Res<()> {
    let (src, dst) = (std::env::current_exe().map_err(|e| e.to_string())?, target()?);
    std::fs::create_dir_all(dst.parent().unwrap()).map_err(|e| e.to_string())?;
    let same = src.canonicalize().ok() == dst.canonicalize().ok() && dst.exists();
    if !same {
        let old = dst.with_extension("old");
        let _ = std::fs::remove_file(&old);
        if dst.exists() { std::fs::rename(&dst, &old).map_err(|e| e.to_string())?; }
        std::fs::copy(&src, &dst).map_err(|e| e.to_string())?;
    }
    let xml = dst.with_file_name("tache.xml");
    let text: Vec<u8> = [0xFEFFu16].into_iter().chain(task_xml(user, &dst.to_string_lossy()).encode_utf16()).flat_map(u16::to_le_bytes).collect();
    std::fs::write(&xml, text).map_err(|e| e.to_string())?;
    let ok = quiet("schtasks.exe", &["/Create", "/F", "/TN", "Givre", "/XML", &xml.to_string_lossy()]);
    let _ = std::fs::remove_file(&xml);
    if !ok { return Err("tâche de démarrage refusée".into()); }
    if !same { Command::new(&dst).args(["--after", &parent.to_string()]).spawn().map_err(|e| e.to_string())?; }
    Ok(())
}
pub fn uninstall() -> Res<()> { if quiet("schtasks.exe", &["/Delete", "/F", "/TN", "Givre"]) { Ok(()) } else { Err("suppression refusée".into()) } }

#[cfg(test)]
mod tests {
    #[test]
    fn task_escapes_names() {
        let x = super::task_xml(r"PC\a<b&c", r"C:\Program Files\Givre\Givre.exe");
        assert!(x.contains(r"PC\a&lt;b&amp;c") && !x.contains("a<b"));
        assert!(x.contains("PT0S"), "la tache ne doit pas etre coupee au bout de trois jours");
    }
}
