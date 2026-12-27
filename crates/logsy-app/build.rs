//! Compiles `logsy.rc` (the brand icon) into the `logsy` executable only.
//! On a target other than Windows there is nothing to compile.

fn main() {
    println!("cargo:rerun-if-changed=logsy.rc");
    println!("cargo:rerun-if-changed=../../assets/brand/icon/logsy.ico");
    if let Err(problem) =
        embed_resource::compile_for("logsy.rc", ["logsy"], embed_resource::NONE).manifest_optional()
    {
        // The build fails rather than ship an executable without its icon.
        panic!("logsy.rc could not be compiled: {problem}");
    }
}
