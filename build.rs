use std::env;
use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    println!("cargo:rerun-if-changed=assets/app.rc");

    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    let res = out.join("app.res");
    let windres = env::var("WINDRES").unwrap_or_else(|_| "windres".into());

    let status = std::process::Command::new(&windres)
        .args(["assets/app.rc", "-O", "coff"])
        .arg(&res)
        .status()
        .expect("failed to run windres");
    assert!(status.success(), "windres failed for icon resource");
    println!("cargo:rustc-link-arg={}", res.display());
}
