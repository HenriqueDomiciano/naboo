use std::env;
use std::fs;
use std::path::PathBuf;

fn main() {
    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();

    // Only run embedded linker setup on bare-metal targets
    if target_os != "none" {
        println!("cargo:rerun-if-changed=build.rs");
        return;
    }

    let out_dir = PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR not set"));
    let manifest_dir =
        PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR not set"));

    // Select per-target memory script if present, falling back to memory.x
    // Example filenames: memory-rp2040.x, memory-stm32.x, or memory.x
    let target_arch = env::var("CARGO_CFG_TARGET_ARCH").unwrap_or_default();
    let candidate_files = [
        manifest_dir.join(format!("memory-{target_arch}.x")),
        manifest_dir.join("memory.x"),
    ];

    if let Some(src_memory) = candidate_files.into_iter().find(|p| p.exists()) {
        fs::copy(&src_memory, out_dir.join("memory.x"))
            .unwrap_or_else(|e| panic!("Failed to copy {}: {e}", src_memory.display()));
        println!("cargo:rustc-link-search={}", out_dir.display());
        println!("cargo:rerun-if-changed={}", src_memory.display());
    }

    println!("cargo:rerun-if-changed=build.rs");
}
