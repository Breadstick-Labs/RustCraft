#[path = "src/avatars/rig/address.rs"]
mod address;
#[path = "src/textures/mob/codec.rs"]
mod codec;
#[path = "build/mobs.rs"]
mod mobs;
#[path = "src/avatars/reef.rs"]
mod reef;
fn main() -> std::io::Result<()> {
    mobs::bake().map_err(std::io::Error::other)?;
    println!("cargo:rerun-if-env-changed=RUSTCRAFT_BUILD_SHA");
    // A packaged binary keeps the source revision even when run outside the checkout.
    if let Ok(sha) = std::env::var("RUSTCRAFT_BUILD_SHA") {
        println!("cargo:rustc-env=RUSTCRAFT_BUILD_SHA={sha}");
    }
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let studio = std::env::var_os("CARGO_FEATURE_ITEM_STUDIO").is_some();
        let (product, description, filename, icon) = if studio {
            (
                "RustCraft Studio",
                "RustCraft Studio",
                "rustcraft-studio.exe",
                "assets/studio.ico",
            )
        } else {
            (
                "RustCraft",
                "RustCraft desktop game",
                "RustCraft.exe",
                "assets/icon.ico",
            )
        };
        println!("cargo:rerun-if-changed={icon}");
        winresource::WindowsResource::new()
            .set_icon(icon)
            .set("ProductName", product)
            .set("CompanyName", "Breadstick Labs")
            .set("FileDescription", description)
            .set("OriginalFilename", filename)
            .compile()?;
    }
    Ok(())
}
