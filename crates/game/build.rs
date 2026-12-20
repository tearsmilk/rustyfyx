fn main() {
    println!("cargo:rerun-if-changed=web-imports.txt");
    if std::env::var("TARGET").unwrap() == "wasm32-unknown-unknown" {
        // Explicit JS imports for quad-storage's pre-Rust-2024 bindings.
        let root = env!("CARGO_MANIFEST_DIR");
        println!("cargo:rustc-link-arg=--allow-undefined-file={root}/web-imports.txt");
    }
}
