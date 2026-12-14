fn main() {
    println!("cargo:rerun-if-changed=assets/nexo.ico");
    println!("cargo:rerun-if-changed=Cargo.toml");
    #[cfg(windows)]
    winresource::WindowsResource::new()
        .set_icon("assets/nexo.ico")
        .set("ProductName", "MUSE AI Interface")
        .set("FileDescription", "MUSE AI Interface")
        .set("CompanyName", "Andreunix")
        .set("OriginalFilename", "muse_nexus.exe")
        .set("ProductVersion", env!("CARGO_PKG_VERSION"))
        .set("FileVersion", env!("CARGO_PKG_VERSION"))
        .compile()
        .expect("Falha ao incorporar o ícone do NEXO");
}
