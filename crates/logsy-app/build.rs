//! Compiles `logsy.rc` (the brand icon and the version resource) into the
//! `logsy` executable only. On a target other than Windows there is nothing to
//! compile.

fn main() {
    println!("cargo:rerun-if-changed=logsy.rc");
    println!("cargo:rerun-if-changed=../../assets/brand/icon/logsy.ico");
    let package = |part: &str| {
        std::env::var(format!("CARGO_PKG_VERSION{part}"))
            .unwrap_or_else(|problem| panic!("Cargo set no CARGO_PKG_VERSION{part}: {problem}"))
    };
    let macros = [
        format!("LOGSY_VERSION_MAJOR={}", package("_MAJOR")),
        format!("LOGSY_VERSION_MINOR={}", package("_MINOR")),
        format!("LOGSY_VERSION_PATCH={}", package("_PATCH")),
        format!("LOGSY_VERSION=\"{}\"", package("")),
    ];
    if let Err(problem) =
        embed_resource::compile_for("logsy.rc", ["logsy"], &macros).manifest_optional()
    {
        // The build fails rather than ship an executable without its icon or
        // its version.
        panic!("logsy.rc could not be compiled: {problem}");
    }
}
