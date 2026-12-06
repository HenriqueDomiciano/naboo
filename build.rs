use std::env;
use std::fs;
use std::path::PathBuf;

fn main() {
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    println!("cargo:rustc-link-search={}", out_dir.display());
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=memory/rp2040.x");
    println!("cargo:rerun-if-changed=memory/stm32l152re.x");

    let is_rp = env::var_os("CARGO_FEATURE_BOARD_RP").is_some();
    let is_stm32 = env::var_os("CARGO_FEATURE_BOARD_STM32").is_some();

    match (is_rp, is_stm32) {
        (true, false) => {
            fs::copy("memory/rp2040.x", out_dir.join("memory.x"))
                .expect("failed to copy RP2040 memory.x");
        }
        (false, true) => {
            fs::copy("memory/stm32l152re.x", out_dir.join("memory.x"))
                .expect("failed to copy STM32L152RE memory.x");
        }
        (true, true) => {
            panic!("Both board-rp and board-stm32 features are enabled; use --no-default-features");
        }
        (false, false) => {
            panic!("Neither board-rp nor board-stm32 feature is enabled");
        }
    }
}
