//! The Windows program's icon and what its properties say.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=icon/autonation.ico");
    #[cfg(windows)]
    if std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "windows") {
        winresource::WindowsResource::new()
            .set_icon("icon/autonation.ico")
            .set("ProductName", "Autonation")
            .set("FileDescription", "Autonation")
            .compile()
            .expect("the icon goes into the program");
    }
}
