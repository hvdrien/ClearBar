fn main() {
    for arg in ["/ENTRY:DllMain", "/NODEFAULTLIB"] {
        println!("cargo:rustc-cdylib-link-arg={arg}");
    }
    println!("cargo:rerun-if-changed=build.rs");
}
