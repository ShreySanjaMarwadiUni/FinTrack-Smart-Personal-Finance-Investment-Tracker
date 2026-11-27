fn main() {
    tauri_build::build();

    // Release Windows builds must use the GUI subsystem so Windows does not
    // create a separate console window behind the Tauri application.
    #[cfg(windows)]
    println!("cargo:rustc-link-arg-bins=/SUBSYSTEM:WINDOWS");
}
