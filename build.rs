fn main() {
    // Le module de PawnIO est facultatif : sans lui, la temperature du processeur n'est pas lue.
    println!("cargo:rerun-if-changed=src/AMDFamily17.bin");
    if std::path::Path::new("src/AMDFamily17.bin").exists() { println!("cargo:rustc-cfg=amd"); }
    tauri_build::build()
}
