//! Only the public release already advertised by the download site can supply an update.
use anyhow::{Context, Result, ensure};
use semver::Version;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    io::Read,
    sync::atomic::{AtomicUsize, Ordering},
    time::Duration,
};

const LATEST: &str = "https://api.github.com/repos/Breadstick-Labs/RustCraft/releases/latest";
const DOWNLOAD: &str = "https://github.com/Breadstick-Labs/RustCraft/releases/download";
const MAX_ARCHIVE: usize = 128 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Platform {
    Windows,
    Linux,
    AppleSilicon,
    IntelMac,
}

impl Platform {
    pub fn current() -> Option<Self> {
        match (std::env::consts::OS, std::env::consts::ARCH) {
            ("windows", "x86_64") => Some(Self::Windows),
            ("linux", "x86_64") => Some(Self::Linux),
            ("macos", "aarch64") => Some(Self::AppleSilicon),
            ("macos", "x86_64") => Some(Self::IntelMac),
            _ => None,
        }
    }

    pub fn archive(self) -> &'static str {
        match self {
            Self::Windows => "RustCraft-windows-x64.zip",
            Self::Linux => "RustCraft-linux-x64.tar.gz",
            Self::AppleSilicon => "RustCraft-macos-arm64.tar.gz",
            Self::IntelMac => "RustCraft-macos-x64.tar.gz",
        }
    }
}

#[derive(Deserialize)]
struct Metadata {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    state: String,
    size: usize,
    digest: Option<String>,
}

#[derive(Clone, Debug)]
pub(super) struct Release {
    pub version: Version,
    pub platform: Platform,
    pub size: usize,
    digest: [u8; 32],
}

impl Metadata {
    fn select(&self, platform: Platform, installed: &Version) -> Result<Option<Release>> {
        ensure!(!self.draft && !self.prerelease, "Unpublished release");
        let version = Version::parse(self.tag_name.strip_prefix('v').context("Invalid tag")?)?;
        ensure!(
            version.pre.is_empty() && version.build.is_empty(),
            "Unstable tag"
        );
        if version <= *installed {
            return Ok(None);
        }
        let mut matches = self
            .assets
            .iter()
            .filter(|asset| asset.name == platform.archive());
        let asset = matches.next().context("Missing client")?;
        ensure!(
            matches.next().is_none() && asset.state == "uploaded",
            "Ambiguous or incomplete upload"
        );
        ensure!(
            (1..=MAX_ARCHIVE).contains(&asset.size),
            "Invalid archive size"
        );
        let sha = asset
            .digest
            .as_deref()
            .and_then(|d| d.strip_prefix("sha256:"))
            .context("Missing SHA-256")?;
        let mut digest = [0; 32];
        hex::decode_to_slice(sha, &mut digest)?;
        Ok(Some(Release {
            version,
            platform,
            size: asset.size,
            digest,
        }))
    }
}

fn agent(seconds: u64) -> ureq::Agent {
    #[expect(
        deprecated,
        reason = "Match the workspace TLS provider used by multiplayer"
    )]
    let provider = rustls::crypto::ring::default_provider();
    let tls = ureq::tls::TlsConfig::builder()
        .unversioned_rustls_crypto_provider(provider.into())
        .build();
    ureq::Agent::config_builder()
        .tls_config(tls)
        .https_only(true)
        .max_redirects(0)
        .timeout_connect(Some(Duration::from_secs(8)))
        .timeout_global(Some(Duration::from_secs(seconds)))
        .user_agent(concat!("RustCraft/", env!("CARGO_PKG_VERSION")))
        .build()
        .new_agent()
}

fn latest() -> Result<Metadata> {
    let mut response = agent(12)
        .get(LATEST)
        .header("Accept", "application/vnd.github+json")
        .call()?;
    ensure!(response.status() == 200, "Unexpected metadata response");
    let bytes = response
        .body_mut()
        .with_config()
        .limit(1024 * 1024)
        .read_to_vec()?;
    Ok(serde_json::from_slice(&bytes)?)
}

pub(super) fn check() -> Result<Option<Release>> {
    let platform = Platform::current().context("Unsupported platform")?;
    latest()?.select(platform, &Version::parse(env!("CARGO_PKG_VERSION"))?)
}

// Keep the verified bytes in this process. A deferred update never executes a
// loose file found in a writable downloads folder on a subsequent launch.
pub(super) struct Verified {
    pub release: Release,
    bytes: Vec<u8>,
}

impl Verified {
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }
}

impl Release {
    pub fn download(self, progress: &AtomicUsize) -> Result<Verified> {
        // Never take a repository, filename or download URL from the response.
        let url = format!("{DOWNLOAD}/v{}/{}", self.version, self.platform.archive());
        let agent = agent(180);
        let mut response = agent.get(&url).call()?;
        if response.status().is_redirection() {
            let location = response
                .headers()
                .get("location")
                .context("Missing asset redirect")?
                .to_str()?;
            ensure!(
                location.starts_with("https://release-assets.githubusercontent.com/"),
                "Unknown asset host"
            );
            response = agent.get(location).call()?;
        }
        ensure!(response.status() == 200, "Unexpected archive response");
        self.verify(response.body_mut().as_reader(), progress)
    }

    fn verify(self, mut input: impl Read, progress: &AtomicUsize) -> Result<Verified> {
        let mut bytes = Vec::with_capacity(self.size);
        let mut chunk = [0; 64 * 1024];
        loop {
            let n = input.read(&mut chunk)?;
            if n == 0 {
                break;
            }
            ensure!(bytes.len() + n <= self.size, "Oversized archive");
            bytes.extend_from_slice(&chunk[..n]);
            progress.store(bytes.len(), Ordering::Relaxed);
        }
        ensure!(bytes.len() == self.size, "Incomplete download");
        ensure!(
            Sha256::digest(&bytes)[..] == self.digest,
            "Incorrect SHA-256"
        );
        Ok(Verified {
            release: self,
            bytes,
        })
    }
}

#[cfg(test)]
impl Verified {
    pub fn fixture(platform: Platform, bytes: Vec<u8>) -> Self {
        Release {
            platform,
            version: Version::parse(env!("CARGO_PKG_VERSION")).unwrap(),
            size: bytes.len(),
            digest: Sha256::digest(&bytes).into(),
        }
        .verify(&bytes[..], &AtomicUsize::new(0))
        .unwrap()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn metadata(tag: &str) -> Metadata {
        serde_json::from_value(json!({
            "tag_name": tag, "draft": false, "prerelease": false,
            "assets": [{
                "state": "uploaded", "name": "RustCraft-linux-x64.tar.gz",
                "size": 3, "digest": format!("sha256:{:x}", Sha256::digest(b"abc")),
            }]
        }))
        .unwrap()
    }

    fn select(m: &Metadata) -> Result<Option<Release>> {
        m.select(Platform::Linux, &Version::new(1, 9, 9))
    }

    #[test]
    fn studio_and_tools_are_never_selected_as_player_updates() {
        let installed = Version::new(1, 4, 1);
        for platform in [
            Platform::Windows,
            Platform::AppleSilicon,
            Platform::IntelMac,
            Platform::Linux,
        ] {
            let mut release = metadata("v1.5.0");
            let mut player = release.assets.pop().unwrap();
            player.name = platform.archive().into();
            for prefix in ["RustCraft-studio-", "RustCraft-tools-"] {
                let mut extra = metadata("v1.5.0").assets.pop().unwrap();
                extra.name = platform.archive().replacen("RustCraft-", prefix, 1);
                extra.size = 100;
                release.assets.push(extra);
            }
            assert!(release.select(platform, &installed).is_err());
            release.assets.push(player);
            let target = release.select(platform, &installed).unwrap().unwrap();
            assert_eq!(target.size, 3);
            assert_eq!(target.version, Version::new(1, 5, 0));
            assert_eq!(target.platform, platform);
        }
    }

    #[test]
    fn strictly_newer_stable_releases_only() {
        assert!(select(&metadata("v1.10.0")).unwrap().is_some());
        for tag in ["v1.9.9", "v1.2.12"] {
            assert!(select(&metadata(tag)).unwrap().is_none());
        }
        for tag in [
            "1.10.0",
            "v1.10",
            "v1.10.00",
            "v1.10.0+build",
            "v1.10.0-rc.1",
        ] {
            assert!(select(&metadata(tag)).is_err());
        }
        let mut release = metadata("v1.10.0");
        release.draft = true;
        assert!(select(&release).is_err());
        release.draft = false;
        release.prerelease = true;
        assert!(select(&release).is_err());
    }

    #[test]
    fn require_one_uploaded_asset_for_this_target_with_size_and_digest() {
        let mut release = metadata("v1.10.0");
        assert!(
            release
                .select(Platform::AppleSilicon, &Version::new(1, 0, 0))
                .is_err()
        );
        release.assets.extend(metadata("v1.10.0").assets);
        assert!(select(&release).is_err());
        release.assets.pop();
        release.assets[0].state = "new".into();
        assert!(select(&release).is_err());
        release.assets[0].state = "uploaded".into();
        for size in [0, MAX_ARCHIVE + 1] {
            release.assets[0].size = size;
            assert!(select(&release).is_err());
        }
        release.assets[0].size = 3;
        for digest in [
            None,
            Some("sha256:abc".to_owned()),
            Some("sha256:".to_owned() + &"z".repeat(64)),
            Some("md5:".to_owned() + &"a".repeat(64)),
        ] {
            release.assets[0].digest = digest;
            assert!(select(&release).is_err());
        }
    }

    #[test]
    fn short_long_and_changed_downloads_never_reach_unpacking() {
        let update = select(&metadata("v1.10.0")).unwrap().unwrap();
        let progress = AtomicUsize::new(0);
        for bad in [&b"ab"[..], b"abcd", b"abd"] {
            assert!(update.clone().verify(bad, &progress).is_err());
        }
        assert_eq!(
            update.verify(&b"abc"[..], &progress).unwrap().bytes(),
            b"abc"
        );
        assert_eq!(progress.load(Ordering::Relaxed), 3);
    }

    #[test]
    #[ignore = "downloads all four public archives without installing or executing them"]
    fn published_clients() -> Result<()> {
        let release = latest()?;
        for platform in [
            Platform::AppleSilicon,
            Platform::IntelMac,
            Platform::Linux,
            Platform::Windows,
        ] {
            let update = release.select(platform, &Version::new(0, 0, 0))?.unwrap();
            println!("Checking {} {}", update.version, platform.archive());
            let directory = tempfile::tempdir()?;
            let archive = update.download(&AtomicUsize::new(0))?;
            let result = archive.unpack(directory.path());
            // Older Mac bundles predate the 1.3 license requirement.
            if matches!(platform, Platform::AppleSilicon | Platform::IntelMac)
                && archive.release.version < Version::new(1, 3, 0)
            {
                assert!(
                    result
                        .unwrap_err()
                        .to_string()
                        .ends_with("Resources/LICENSE")
                );
            } else {
                result?;
            }
            assert_eq!(directory.path().read_dir()?.count(), 1);
            assert!(directory.path().join(platform.executable()).is_file());
        }
        Ok(())
    }
}
