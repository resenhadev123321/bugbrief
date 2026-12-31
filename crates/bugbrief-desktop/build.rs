fn main() {
    println!("cargo:rerun-if-changed=../../assets/logo.ico");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let out_dir = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap());
        let rc_path = out_dir.join("bugbrief.rc");
        let res_path = out_dir.join("bugbrief.res");
        let ico_path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/logo.ico")
            .canonicalize()
            .expect("assets/logo.ico deve existir");

        let ico_escaped = ico_path.to_string_lossy().replace('\\', "\\\\");
        std::fs::write(&rc_path, format!("1 ICON \"{ico_escaped}\"\n"))
            .expect("falha ao criar bugbrief.rc");

        let status = std::process::Command::new("llvm-rc")
            .args([
                "/FO",
                res_path.to_str().unwrap(),
                rc_path.to_str().unwrap(),
            ])
            .status();

        if let Ok(st) = status {
            if st.success() {
                println!("cargo:rustc-link-arg-bins={}", res_path.display());
            }
        }
    }
}
