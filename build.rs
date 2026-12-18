use std::{env, path::PathBuf, process::Command};
fn main() {
    use sha2::{Digest, Sha256};
    let mut hash = Sha256::new();
    let mut paths: Vec<_> = std::fs::read_dir("src")
        .unwrap()
        .map(|p| p.unwrap().path())
        .collect();
    paths.extend(["Cargo.lock", "Cargo.toml", "build.rs", "assets/synora.rc"].map(PathBuf::from));
    paths.sort();
    println!("cargo:rerun-if-changed=src");
    for p in paths {
        println!("cargo:rerun-if-changed={}", p.display());
        hash.update(std::fs::read(p).unwrap());
    }
    let rust = Command::new(env::var_os("RUSTC").unwrap())
        .arg("--version")
        .output()
        .unwrap();
    println!(
        "cargo:rustc-env=SYNORA_COMPILER={}",
        String::from_utf8_lossy(&rust.stdout).trim()
    );
    println!(
        "cargo:rustc-env=SYNORA_TARGET={}",
        env::var("TARGET").unwrap()
    );
    println!(
        "cargo:rustc-env=SYNORA_PROFILE={}",
        env::var("PROFILE").unwrap()
    );
    println!(
        "cargo:rustc-env=SYNORA_REV={}",
        &format!("{:x}", hash.finalize())[..10]
    );
    println!(
        "cargo:rustc-env=SYNORA_BUILT={}",
        chrono::Utc::now().format("%B %-d, %Y at %H:%M UTC")
    );
    println!("cargo:rerun-if-changed=assets/synora.ico");
    println!("cargo:rerun-if-changed=assets/synora.rc");
    if env::var("CARGO_CFG_TARGET_OS").unwrap() != "windows" {
        return;
    }
    if env::var("CARGO_CFG_TARGET_ENV").unwrap() == "gnu" {
        let out = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("synora.o");
        let tool = env::var("WINDRES").unwrap_or_else(|_| "x86_64-w64-mingw32-windres".into());
        assert!(
            Command::new(tool)
                .args(["-I.", "-i", "assets/synora.rc", "-O", "coff", "-o"])
                .arg(&out)
                .status()
                .unwrap()
                .success()
        );
        println!("cargo:rustc-link-arg={}", out.display());
    } else {
        #[cfg(target_os = "windows")]
        embed_resource::compile("assets/synora.rc", embed_resource::NONE)
            .manifest_required()
            .unwrap();
    }
}
