//! Makes the C++ side of the joint.

use std::path::PathBuf;
use std::{env, fs, io};

fn main() -> io::Result<()> {
    cxx_build::bridge("src/lib.rs")
        .std("c++20")
        .compile("bridge-cxx");
    println!("cargo::rerun-if-changed=src/lib.rs");
    println!("cargo::rerun-if-env-changed=SEAGLASS_HEADERS");
    // The compiler of Windows can't follow the links that `cxx` leaves.
    if let (Some(out), Some(headers)) = (env::var_os("OUT_DIR"), env::var_os("SEAGLASS_HEADERS")) {
        let made = PathBuf::from(out).join("cxxbridge/include/bridge/src/lib.rs.h");
        let place = PathBuf::from(headers).join("bridge/src");
        fs::create_dir_all(&place)?;
        fs::copy(made, place.join("lib.rs.h"))?;
    }
    Ok(())
}
