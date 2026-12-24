//! Finds, verifies and installs new versions. Nothing here runs until the user checks
//! for updates or turns on daily checks.
mod install;
#[cfg(test)]
mod tests;

pub use install::{clean, install};
use install::{package, Package};
use semver::Version;
use sigstore_verify::{
    crypto,
    trust_root::{SigstoreInstance, TrustedRoot},
    types::{Bundle, Sha256Hash, SignatureContent, Statement},
    IdentityMatcher, VerificationPolicy, Verifier,
};
use std::{io::Read, sync::Arc, time::Duration};

const REPO: &str = "Gazyava-Technologies-LTD/redan";
/// Far above the size of any package, to stop an endless download.
const MAX_BYTES: u64 = 200 << 20;

#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    pub version: Version,
    /// The package that can replace this copy of Redan, if it can replace itself.
    file: Option<String>,
}
impl Release {
    pub fn installable(&self) -> bool {
        self.file.is_some()
    }
    pub fn page(&self) -> String {
        format!("https://github.com/{REPO}/releases/tag/v{}", self.version)
    }
}
/// A downloaded package whose provenance was checked. It stays in memory until it is
/// installed, so no other program can change it on disk in between.
pub struct Download {
    pub version: Version,
    bytes: Vec<u8>,
}
#[derive(Clone, Default)]
pub enum State {
    #[default]
    Idle,
    Checking,
    Current,
    Available(Release),
    Downloading(Release, u64),
    Ready(Arc<Download>),
    Installing,
    Failed(String),
}
impl State {
    /// Whether a new check would interrupt something or repeat what is already known.
    pub fn busy(&self) -> bool {
        matches!(
            self,
            Self::Checking | Self::Downloading(..) | Self::Ready(_) | Self::Installing
        )
    }
}

/// The body at this address, or `None` if there is nothing there.
fn get(url: &str, limit: Duration) -> Result<Option<ureq::Body>, String> {
    use ureq::tls::{RootCerts, TlsConfig};
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .https_only(true)
        .timeout_connect(Some(Duration::from_secs(20)))
        .timeout_global(Some(limit))
        // GitHub requires a user agent. Leave the version out, it needs no more than the name.
        .user_agent("Redan")
        .tls_config(
            TlsConfig::builder()
                .root_certs(RootCerts::PlatformVerifier)
                .build(),
        )
        .build()
        .into();
    match agent.get(url).call() {
        Ok(response) => Ok(Some(response.into_body())),
        Err(ureq::Error::StatusCode(404)) => Ok(None),
        Err(ureq::Error::StatusCode(403 | 429)) => {
            Err("GitHub is limiting requests. Try again later.".into())
        }
        Err(ureq::Error::StatusCode(code)) => Err(format!("GitHub answered with error {code}.")),
        Err(_) => Err("Could not reach GitHub. Check your connection.".into()),
    }
}
fn api(path: &str) -> Result<serde_json::Value, String> {
    let url = format!("https://api.github.com/repos/{REPO}/{path}");
    let Some(body) = get(&url, Duration::from_secs(60))? else {
        return Ok(serde_json::Value::Null);
    };
    serde_json::from_reader(body.into_with_config().limit(10 << 20).reader())
        .map_err(|_| "GitHub sent an unreadable answer.".into())
}

/// The latest published release, if it is newer than this version.
pub fn check() -> Result<Option<Release>, String> {
    newer(
        &api("releases/latest")?,
        env!("CARGO_PKG_VERSION"),
        &package(),
    )
}
fn newer(
    latest: &serde_json::Value,
    current: &str,
    package: &Package,
) -> Result<Option<Release>, String> {
    let version = latest["tag_name"]
        .as_str()
        .and_then(|tag| Version::parse(tag.strip_prefix('v')?).ok())
        .ok_or("GitHub sent an unreadable answer.")?;
    if Version::parse(current).is_ok_and(|current| version <= current) {
        return Ok(None);
    }
    let file = package.file(&version).filter(|name| {
        let mut assets = latest["assets"].as_array().into_iter().flatten();
        assets.any(|a| a["name"] == name.as_str())
    });
    Ok(Some(Release { version, file }))
}

/// Download the package for this copy of Redan and check who built it.
pub fn download(release: &Release, progress: impl Fn(u64)) -> Result<Download, String> {
    let version = &release.version;
    let name = release.file.as_deref().ok_or("No package to download.")?;
    let url = format!("https://github.com/{REPO}/releases/download/v{version}/{name}");
    let body = get(&url, Duration::from_secs(20 * 60))?.ok_or("No package to download.")?;
    let total = body.content_length().unwrap_or(0);
    let mut reader = body.into_with_config().limit(MAX_BYTES).reader();
    let mut bytes = vec![];
    let mut shown = 0;
    let mut chunk = vec![0; 64 << 10];
    loop {
        match reader.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => bytes.extend_from_slice(&chunk[..n]),
            Err(_) => return Err("The download was interrupted. Try again.".into()),
        }
        let percent = (bytes.len() as u64 * 100).checked_div(total).unwrap_or(0);
        if percent > shown {
            shown = percent;
            progress(percent.min(100));
        }
    }
    let digest = crypto::sha256(&bytes);
    let proof = api(&format!("attestations/sha256:{}", digest.to_hex()))?;
    verify(digest, name, version, &proof)?;
    Ok(Download {
        version: version.clone(),
        bytes,
    })
}

const UNVERIFIED: &str = "The download did not pass verification. Nothing was installed.";
/// Check that Redan's release workflow built this exact file, under this name, for this
/// version. The signature comes from GitHub's build and is checked against the Sigstore
/// certificates and log keys compiled into Redan. A changed release file, or an old package
/// published as a new version, fails here.
fn verify(
    digest: Sha256Hash,
    name: &str,
    version: &Version,
    proof: &serde_json::Value,
) -> Result<(), String> {
    let signer =
        format!("https://github.com/{REPO}/.github/workflows/desktop.yml@refs/tags/v{version}");
    let policy = VerificationPolicy::new(
        IdentityMatcher::Uri(signer),
        "https://token.actions.githubusercontent.com",
    );
    let root = TrustedRoot::from_embedded(SigstoreInstance::PublicGood).map_err(|_| UNVERIFIED)?;
    let verifier = Verifier::new(&root).map_err(|_| UNVERIFIED)?;
    let mut attestations = proof["attestations"].as_array().into_iter().flatten();
    let verified = attestations.any(|a| {
        let Ok(bundle) = serde_json::from_value::<Bundle>(a["bundle"].clone()) else {
            return false;
        };
        verifier.verify(digest, &bundle, &policy).is_ok() && names(&bundle, digest, name)
    });
    verified.then_some(()).ok_or(UNVERIFIED.into())
}
/// Whether the signed statement lists this file under this name.
fn names(bundle: &Bundle, digest: Sha256Hash, name: &str) -> bool {
    let SignatureContent::DsseEnvelope(envelope) = &bundle.content else {
        return false;
    };
    serde_json::from_slice::<Statement>(envelope.payload.as_bytes()).is_ok_and(|s| {
        s.subject
            .iter()
            .any(|f| f.name == name && f.digest.sha256 == Some(digest))
    })
}
