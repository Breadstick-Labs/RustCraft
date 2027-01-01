//! Print the canonical identities for a release-to-release mapping diff.
fn main() -> std::io::Result<()> {
    rustcraft_survival::registry::write_manifest(std::io::stdout().lock())
}
