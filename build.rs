use std::env;
use std::fs;
use std::path::{Path, PathBuf};

fn main() {
    let manifest_dir =
        PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR is not set"));
    let vendor_dir = manifest_dir.join("vendor");
    let sdl3_dir = vendor_dir.join("sdl3");

    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed={}", vendor_dir.display());
    println!("cargo:rustc-link-search=native={}", sdl3_dir.display());

    let dll_src = sdl3_dir.join("SDL3.dll");
    if !dll_src.is_file() {
        panic!(
            "Missing SDL3.dll at {}. Please place SDL3.dll in vendor/sdl3.",
            dll_src.display()
        );
    }

    let out_dir = PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR is not set"));
    let profile = env::var("PROFILE").expect("PROFILE is not set");
    let profile_dir = out_dir
        .ancestors()
        .find(|dir| dir.file_name().is_some_and(|name| name == profile.as_str()))
        .unwrap_or_else(|| {
            panic!(
                "Could not find profile directory '{profile}' above OUT_DIR ({})",
                out_dir.display()
            )
        });

    copy_dll(&dll_src, &profile_dir.join("SDL3.dll"));

    for subfolder in ["deps", "examples"] {
        let dir = profile_dir.join(subfolder);
        if dir.is_dir() {
            copy_dll(&dll_src, &dir.join("SDL3.dll"));
        }
    }
}

fn copy_dll(src: &Path, dst: &Path) {
    if let Err(err) = fs::copy(src, dst) {
        panic!(
            "Failed to copy {} to {}: {err}",
            src.display(),
            dst.display()
        );
    }
}
