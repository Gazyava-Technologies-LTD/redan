use super::{install::*, *};
use serde_json::json;
use std::path::Path;

/// GitHub's attestation for the files of Redan 0.5.2.
fn proof() -> serde_json::Value {
    serde_json::from_slice(include_bytes!("../../../tests/provenance.json")).unwrap()
}
const SETUP: &str = "Redan_0.5.2_x64-setup.exe";
fn digest() -> Sha256Hash {
    Sha256Hash::from_hex("0a25dadf380b04b485aa7d41b04c1e73b5752ec5d77db663502d9894d9132dc8")
        .unwrap()
}
fn version(v: &str) -> Version {
    Version::parse(v).unwrap()
}

#[test]
fn accepts_a_file_that_the_release_workflow_built() {
    verify(digest(), SETUP, &version("0.5.2"), &proof()).unwrap();
}

#[test]
fn rejects_anything_the_release_workflow_did_not_sign() {
    let check = |digest, name, v, proof: &serde_json::Value| {
        verify(digest, name, &version(v), proof).is_ok()
    };
    // A changed file.
    assert!(!check(crypto::sha256(b"changed"), SETUP, "0.5.2", &proof()));
    // An old package published again as a newer version.
    assert!(!check(digest(), SETUP, "0.5.3", &proof()));
    assert!(!check(
        digest(),
        "Redan_0.5.3_x64-setup.exe",
        "0.5.2",
        &proof()
    ));
    // Another file of the same release.
    assert!(!check(digest(), "Redan_0.5.2_amd64.deb", "0.5.2", &proof()));
    // No attestation at all.
    assert!(!check(
        digest(),
        SETUP,
        "0.5.2",
        &json!({"attestations": []})
    ));
    assert!(!check(digest(), SETUP, "0.5.2", &serde_json::Value::Null));
}

#[test]
fn rejects_a_changed_attestation() {
    let envelope = "/attestations/0/bundle/dsseEnvelope";
    for part in ["payload", "signatures/0/sig"] {
        let mut proof = proof();
        let value = proof.pointer_mut(&format!("{envelope}/{part}")).unwrap();
        let text = value.as_str().unwrap();
        let swapped = if &text[40..41] == "A" { "B" } else { "A" };
        *value = format!("{}{swapped}{}", &text[..40], &text[41..]).into();
        assert!(verify(digest(), SETUP, &version("0.5.2"), &proof).is_err());
    }
    let mut proof = proof();
    let bundle = proof.pointer_mut("/attestations/0/bundle/verificationMaterial");
    bundle.unwrap()["tlogEntries"] = json!([]);
    assert!(verify(digest(), SETUP, &version("0.5.2"), &proof).is_err());
}

#[test]
fn offers_only_newer_versions() {
    let latest = json!({"tag_name": "v0.10.0", "assets": [{"name": "Redan_0.10.0_amd64.deb"}]});
    let offer = |current, package| newer(&latest, current, &package).unwrap();
    assert_eq!(offer("0.10.0", Package::Deb), None);
    assert_eq!(offer("0.11.0", Package::Deb), None);
    let release = offer("0.9.9", Package::Deb).unwrap();
    assert!(release.installable());
    assert_eq!(
        release.page(),
        "https://github.com/Gazyava-Technologies-LTD/redan/releases/tag/v0.10.0"
    );
    // A missing package or an unknown installation still learns about the version.
    assert!(!offer("0.9.9", Package::Setup).unwrap().installable());
    assert!(!offer("0.9.9", Package::Other).unwrap().installable());
    for bad in [json!({}), json!({"tag_name": "v../../x"}), json!(null)] {
        assert!(newer(&bad, "0.5.2", &Package::Deb).is_err());
    }
}

fn scratch(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("redan-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
#[cfg(target_arch = "x86_64")]
fn tells_installed_and_portable_windows_copies_apart() {
    let dir = scratch("detect");
    let exe = dir.join("redan.exe");
    assert_eq!(detect(&exe, "windows"), Package::Portable(exe.clone()));
    std::fs::write(dir.join("uninstall.exe"), "").unwrap();
    assert_eq!(detect(&exe, "windows"), Package::Setup);
    std::fs::remove_dir_all(dir).unwrap();
    let nix = Path::new("/nix/store/abc-redan/bin/redan");
    assert_eq!(detect(nix, "linux"), Package::Other);
}

#[test]
#[cfg(target_arch = "aarch64")]
fn replaces_only_a_mac_app_that_stays_in_place() {
    let app = Path::new("/Applications/Redan.app");
    let exe = app.join("Contents/MacOS/redan");
    assert_eq!(detect(&exe, "macos"), Package::App(app.into()));
    let moved = "/private/var/folders/x/T/AppTranslocation/1/d/Redan.app/Contents/MacOS/redan";
    assert_eq!(detect(Path::new(moved), "macos"), Package::Other);
    assert_eq!(
        detect(Path::new("/tmp/target/release/redan"), "macos"),
        Package::Other
    );
}

#[test]
fn swap_keeps_the_old_version_when_the_new_one_is_missing() {
    let dir = scratch("swap");
    let (new, current) = (dir.join("new"), dir.join("current"));
    std::fs::write(&current, "old").unwrap();
    assert!(swap(&new, &current).is_err());
    assert_eq!(std::fs::read(&current).unwrap(), b"old");
    std::fs::write(&new, "new").unwrap();
    swap(&new, &current).unwrap();
    assert_eq!(std::fs::read(&current).unwrap(), b"new");
    std::fs::remove_dir_all(dir).unwrap();
}

/// Windows keeps a running executable open, which is when an update replaces it.
#[test]
#[cfg(windows)]
fn swap_replaces_a_running_executable() {
    let dir = scratch("running");
    let (new, current) = (dir.join("new"), dir.join("current.exe"));
    let ping = Path::new(&std::env::var("SystemRoot").unwrap()).join("System32/ping.exe");
    std::fs::copy(ping, &current).unwrap();
    let mut running = std::process::Command::new(&current)
        .args(["-n", "30", "127.0.0.1"])
        .stdout(std::process::Stdio::null())
        .spawn()
        .unwrap();
    std::fs::write(&new, "new").unwrap();
    let swapped = swap(&new, &current);
    running.kill().unwrap();
    running.wait().unwrap();
    swapped.unwrap();
    assert_eq!(std::fs::read(&current).unwrap(), b"new");
    std::fs::remove_dir_all(dir).unwrap();
}

/// Set `REDAN_DMG` to a packaged disk image.
#[test]
#[ignore]
#[cfg(target_os = "macos")]
fn replaces_an_app_from_a_disk_image() {
    let dir = scratch("app");
    let image = dir.join("update.dmg");
    std::fs::copy(std::env::var("REDAN_DMG").unwrap(), &image).unwrap();
    let app = dir.join("Redan.app");
    std::fs::create_dir(&app).unwrap();
    std::fs::write(app.join("old"), "").unwrap();
    replace_app(&image, &app).unwrap();
    assert!(app.join("Contents/Info.plist").exists() && !app.join("old").exists());
    let mut left: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|f| f.unwrap().file_name().into_string().unwrap())
        .collect();
    left.sort();
    assert_eq!(left, ["Redan.app", "mount", "update.dmg"]);
    std::fs::remove_dir_all(dir).unwrap();
}

/// Downloads the latest release and verifies it. Needs a network connection.
#[test]
#[ignore]
fn downloads_and_verifies_the_latest_release() {
    let latest = api("releases/latest").unwrap();
    for package in [
        Package::Setup,
        Package::Deb,
        Package::Portable("redan.exe".into()),
    ] {
        let release = newer(&latest, "0.0.1", &package).unwrap().unwrap();
        let file = download(&release, |_| {}).unwrap();
        assert_eq!(file.version, release.version);
        assert!(file.bytes.len() > 1 << 20);
    }
}
