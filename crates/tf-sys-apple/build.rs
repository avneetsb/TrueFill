//! Build script for `tf-sys-apple`: detects `aarch64-apple-darwin` at build time and emits
//! `TF_NATIVE_SIMD_ENABLED` + shader change tracking without calling `std::env::var`.

fn main() {
    println!("cargo:rerun-if-changed=shaders/black76.metal");
    println!("cargo:rerun-if-changed=shaders/black76_batch.metal");

    let is_apple_silicon = cfg!(all(target_os = "macos", target_arch = "aarch64"));
    println!(
        "cargo:rustc-env=TF_NATIVE_SIMD_ENABLED={}",
        if is_apple_silicon { "true" } else { "false" }
    );
}
