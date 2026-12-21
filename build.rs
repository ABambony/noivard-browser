use std::{env, fs, path::PathBuf, process::Command};
#[path = "src/cosmetic_filter.rs"]
#[allow(dead_code)]
mod cosmetic_filter;
#[path = "src/filter_rules.rs"]
mod filter_rules;
#[path = "src/filter_build.rs"]
mod filter_build;
fn main() {
    println!("cargo:rerun-if-changed=src/cosmetic_filter.rs");
    println!("cargo:rerun-if-changed=src/filter_build.rs");
    println!("cargo:rerun-if-changed=src/filter_rules.rs");
    filter_build::compile(&PathBuf::from(env::var_os("OUT_DIR").unwrap()));
    for f in [
        "app.rc",
        "assets/app.ico",
        "assets/app.manifest",
        "Cargo.toml",
    ] {
        println!("cargo:rerun-if-changed={f}");
    }
    if env::var("TARGET").unwrap() != "x86_64-pc-windows-gnu" {
        return;
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let ver = env!("CARGO_PKG_VERSION");
    let manifest = out.join("app.manifest");
    fs::write(
        &manifest,
        include_str!("assets/app.manifest").replace("@VERSION@", ver),
    )
    .unwrap();
    let rc = out.join("app.rc");
    fs::write(
        &rc,
        include_str!("app.rc")
            .replace("@VERSION@", ver)
            .replace("@TUPLE@", &format!("{},0", ver.replace('.', ",")))
            .replace(
                "assets/app.manifest",
                &manifest.to_string_lossy().replace('\\', "/"),
            ),
    )
    .unwrap();
    let obj = out.join("resources.o");
    let cmd = env::var("WINDRES").unwrap_or("x86_64-w64-mingw32-windres".into());
    assert!(Command::new(cmd)
        .arg("-i")
        .arg(rc)
        .args(["-O", "coff", "-o"])
        .arg(&obj)
        .status()
        .unwrap()
        .success());
    println!("cargo:rustc-link-arg={}", obj.display());
}
