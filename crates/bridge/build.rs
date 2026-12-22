//! On Linux the library carries its own unwinder. Flutter's engine exports one too
//! (LLVM's), and without this the dynamic linker mixes the two: the first panic, or
//! stack trace recorded for an error, then crashes the whole app.
use std::env::var;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let is = |k: &str, v: &str| var(k).is_ok_and(|x| x == v);
    if is("CARGO_CFG_TARGET_OS", "linux") && is("CARGO_CFG_TARGET_ENV", "gnu") {
        // all of it, ahead of the shared libgcc_s, and kept out of the exported names
        for arg in [
            "--whole-archive",
            "-lgcc_eh",
            "--no-whole-archive",
            "--exclude-libs,libgcc_eh.a",
            "-Bsymbolic",
        ] {
            println!("cargo:rustc-cdylib-link-arg=-Wl,{arg}");
        }
    }
}
