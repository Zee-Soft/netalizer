extern crate cmake;

fn main() {
    // Builds the project in the directory located in `ICS_VSBIO`, installing it
    // into $OUT_DIR
    let dst = cmake::build("ICS_VSBIO");

    println!("cargo:rustc-link-search=native={}", dst.display());
    println!("cargo:rustc-link-lib=static=vsb-io");
}

