//! Makes the C++ side of the joint, under the name that the window's code knows.

fn main() {
    cxx_build::CFG.include_prefix = "bridge";
    cxx_build::bridge("src/lib.rs")
        .std("c++20")
        .compile("trial-cxx");
    println!("cargo::rerun-if-changed=src/lib.rs");
}
