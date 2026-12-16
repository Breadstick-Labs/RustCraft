fn main() -> std::io::Result<()> {
    println!("cargo:rerun-if-env-changed=RUSTCRAFT_BUILD_SHA");
    // A packaged binary keeps the source revision even when run outside the checkout.
    if let Ok(sha) = std::env::var("RUSTCRAFT_BUILD_SHA") {
        println!("cargo:rustc-env=RUSTCRAFT_BUILD_SHA={sha}");
    }
    println!("cargo:rerun-if-changed=assets/icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let studio = std::env::var_os("CARGO_FEATURE_ITEM_STUDIO").is_some();
        let (product, description, filename) = if studio {
            (
                "RustCraft QA Studio",
                "RustCraft QA Studio",
                "rustcraft-studio.exe",
            )
        } else {
            ("RustCraft", "RustCraft desktop game", "RustCraft.exe")
        };
        winresource::WindowsResource::new()
            .set_icon("assets/icon.ico")
            .set("ProductName", product)
            .set("CompanyName", "Breadstick Labs")
            .set("FileDescription", description)
            .set("OriginalFilename", filename)
            .compile()?;
    }
    Ok(())
}
