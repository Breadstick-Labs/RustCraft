"""Stage a separate instrumentation build. Never modify Cargo's registry or the release lockfile."""

import argparse
import os
import shutil
import tomllib
from pathlib import Path

args = argparse.ArgumentParser(description=__doc__)
args.add_argument("--delays", action="store_true", help="Include isolated delay probes")
options = args.parse_args()

base = Path(__file__).resolve().parents[2]
out = base / "target/interaction"
out.mkdir(parents=True, exist_ok=True)


def sync(src, dst):
    if not dst.exists() or src.read_bytes() != dst.read_bytes():
        dst.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(src, dst)


def tree(src, dst):
    for f in src.rglob("*"):
        if f.is_file() and f.suffix not in (".key", ".rcnet", ".rcvox"):
            sync(f, dst / f.relative_to(src))


for name in ["native", "multiplayer", "voxel", "survival", "src", "docs/v1/reference"]:
    tree(base / name, out / name)
for name in ["Cargo.toml", "Cargo.lock", "rust-toolchain.toml"]:
    if name != "Cargo.lock" or not (out / name).exists():
        sync(base / name, out / name)
version = next(
    p["version"]
    for p in tomllib.loads((base / "Cargo.lock").read_text())["package"]
    if p["name"] == "wgpu"
)
registry = Path(os.getenv("CARGO_HOME", Path.home() / ".cargo")) / "registry/src"
origin = next(registry.glob("index.crates.io-*/wgpu-" + version))
vendor = out / "gpu-hook"
if not vendor.exists():
    tree(origin, vendor)
    path = vendor / "src/api/surface_texture.rs"
    src = path.read_text()
    assert src.count("self.detail.present();") == 1
    path.write_text(
        src.replace(
            "impl SurfaceTexture {",
            """static TRACE: std::sync::OnceLock<fn()> = std::sync::OnceLock::new();
impl SurfaceTexture {
    /// Diagnostic build only. Called after the backend presentation request.
    pub fn observe_present(callback:fn()){let _ = TRACE.set(callback);}
""",
            1,
        ).replace(
            "self.detail.present();",
            "self.detail.present(); if let Some(cb)=TRACE.get(){cb();}",
        )
    )
manifest = out / "Cargo.toml"
manifest.write_text(
    (base / "Cargo.toml").read_text()
    + '\n[patch.crates-io]\nwgpu = { path = "gpu-hook" }\n'
)
# The normal feature build still compiles without our WGPU hook and records paint only.
trace = out / "native/src/interaction.rs"
trace.write_text(
    trace.read_text().replace(
        "// PRESENT_HOOK",
        'wgpu::SurfaceTexture::observe_present(||mark("present",0,0));',
    )
)
if options.delays:
    from delays import instrument

    instrument(out)
print(out)
