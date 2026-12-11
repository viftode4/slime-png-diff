fn main() {
    let mut b = cc::Build::new();
    b.file("shim/lpshim.c").flag_if_supported("-O1");
    if let Ok(inc) = std::env::var("LIBPNG_INCLUDE") { b.include(inc); }
    b.compile("lpshim");
    println!("cargo:rustc-link-lib=png16");
    println!("cargo:rustc-link-lib=z");
    println!("cargo:rerun-if-changed=shim/lpshim.c");
}
