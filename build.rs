//! Puts the logo and version on the exe.
fn main() {
    println!("cargo:rerun-if-changed=assets/logo.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "windows") {
        winresource::WindowsResource::new().set_icon("assets/logo.ico").compile().expect("the logo goes on the exe");
    }
}
