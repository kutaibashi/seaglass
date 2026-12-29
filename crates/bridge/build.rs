//! Makes the C++ side of the joint.

fn main() {
    cxx_build::bridge("src/lib.rs")
        .std("c++20")
        .compile("bridge-cxx");
    println!("cargo::rerun-if-changed=src/lib.rs");
}
