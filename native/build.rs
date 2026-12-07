fn main() -> std::io::Result<()> {
    println!("cargo:rerun-if-env-changed=RUSTCRAFT_BUILD_SHA");
    // A packaged binary keeps the source revision even when run outside the checkout.
    if let Ok(sha) = std::env::var("RUSTCRAFT_BUILD_SHA") {
        println!("cargo:rustc-env=RUSTCRAFT_BUILD_SHA={sha}");
    }
    println!("cargo:rerun-if-changed=assets/icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        winresource::WindowsResource::new()
            .set_icon("assets/icon.ico")
            .set("ProductName", "RustCraft")
            .set("CompanyName", "Breadstick Labs")
            .set("FileDescription", "RustCraft desktop game")
            .set("OriginalFilename", "RustCraft.exe")
            .compile()?;
    }
    Ok(())
}
