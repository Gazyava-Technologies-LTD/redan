use super::Download;
use semver::Version;
use std::{
    fs, io,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

/// How this copy of Redan was installed, which decides how it can be replaced.
#[derive(Debug, PartialEq)]
pub(super) enum Package {
    /// The Windows installer, which also updates the uninstaller entry.
    Setup,
    /// A single Windows executable at this path.
    Portable(PathBuf),
    /// A macOS application bundle at this path.
    App(PathBuf),
    Deb,
    /// Nix, builds from source and anything else that Redan should not replace.
    Other,
}
impl Package {
    pub(super) fn file(&self, version: &Version) -> Option<String> {
        let suffix = match self {
            Self::Setup => "x64-setup.exe",
            Self::Portable(_) => "x64-portable.exe",
            Self::App(_) => "aarch64.dmg",
            Self::Deb => "amd64.deb",
            Self::Other => return None,
        };
        Some(format!("Redan_{version}_{suffix}"))
    }
}
const DEB_PATH: &str = "/usr/bin/redan";
pub(super) fn package() -> Package {
    let exe = std::env::current_exe();
    match exe {
        Ok(exe) if !cfg!(debug_assertions) => detect(&exe, std::env::consts::OS),
        _ => Package::Other,
    }
}
pub(super) fn detect(exe: &Path, os: &str) -> Package {
    let arch = std::env::consts::ARCH;
    match os {
        "windows" if arch == "x86_64" => {
            if exe.with_file_name("uninstall.exe").exists() {
                Package::Setup
            } else {
                Package::Portable(exe.into())
            }
        }
        "macos" if arch == "aarch64" => match exe.ancestors().nth(3) {
            // macOS runs a quarantined app from a read-only copy until it is moved.
            Some(app)
                if app.extension().is_some_and(|x| x == "app")
                    && !exe
                        .components()
                        .any(|c| c.as_os_str() == "AppTranslocation") =>
            {
                Package::App(app.into())
            }
            _ => Package::Other,
        },
        "linux" if arch == "x86_64" && exe == Path::new(DEB_PATH) => {
            let owned = quiet("dpkg-query").args(["--search", DEB_PATH]).status();
            if owned.is_ok_and(|s| s.success()) {
                Package::Deb
            } else {
                Package::Other
            }
        }
        _ => Package::Other,
    }
}
fn quiet(program: &str) -> Command {
    let mut c = Command::new(program);
    c.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    c
}
fn run(command: &mut Command) -> io::Result<()> {
    if command.status()?.success() {
        Ok(())
    } else {
        Err(io::Error::other("command failed"))
    }
}
fn folder() -> Option<PathBuf> {
    Some(dirs::cache_dir()?.join("app.redan.desktop").join("update"))
}
/// Where the previous executable or app waits until the new one has started.
fn aside(path: &Path) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_owned();
    name.push(".before-update");
    path.with_file_name(name)
}
/// Remove what the last update left behind.
pub fn clean() {
    if let Some(folder) = folder() {
        let _ = fs::remove_dir_all(folder);
    }
    if let Package::Portable(exe) = package() {
        let _ = fs::remove_file(aside(&exe));
    }
}
/// Put `new` in place of `current`, or leave `current` as it was.
pub(super) fn swap(new: &Path, current: &Path) -> io::Result<()> {
    let old = aside(current);
    // Windows cannot overwrite a running executable, but it can rename it.
    fs::rename(current, &old)?;
    fs::rename(new, current).inspect_err(|_| {
        let _ = fs::rename(&old, current);
    })
}

/// Install a verified download. Returns the command that finishes the update, to run just
/// before Redan quits.
pub fn install(download: &Download) -> Result<Command, String> {
    let package = package();
    let name = package
        .file(&download.version)
        .ok_or("This copy of Redan cannot replace itself.")?;
    let folder = folder().ok_or("Could not find a folder for the update.")?;
    let file = folder.join(name);
    let write = || {
        // Start empty, so the installer cannot pick up files from an earlier run.
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder)?;
        fs::write(&file, &download.bytes)
    };
    match package {
        Package::Setup => {
            write().map_err(|_| "Could not write the update to disk.")?;
            // Show progress only, start Redan afterwards, and keep existing shortcuts.
            let mut setup = Command::new(file);
            setup.args(["/P", "/R", "/UPDATE"]);
            Ok(setup)
        }
        Package::Portable(exe) => {
            let mut new = exe.file_name().unwrap_or_default().to_owned();
            new.push(".update");
            let new = exe.with_file_name(new);
            fs::write(&new, &download.bytes)
                .and_then(|_| swap(&new, &exe))
                .map_err(|_| {
                    let _ = fs::remove_file(&new);
                    "Redan cannot replace itself in this folder. Move it to one you can write to."
                })?;
            Ok(Command::new(exe))
        }
        Package::App(app) => {
            write().map_err(|_| "Could not write the update to disk.")?;
            replace_app(&file, &app).map_err(|_| {
                "Could not replace Redan. Move it to Applications, or install the disk image."
            })?;
            let mut open = Command::new("/usr/bin/open");
            open.arg("-n").arg(app);
            Ok(open)
        }
        Package::Deb => {
            write().map_err(|_| "Could not write the update to disk.")?;
            // The desktop asks for an administrator password.
            let status = quiet("pkexec")
                .args(["apt-get", "install", "--yes"])
                .arg(&file)
                .status()
                .map_err(|_| "Install pkexec to update from here, or install the .deb yourself.")?;
            match status.code() {
                Some(0) => Ok(Command::new(DEB_PATH)),
                Some(126 | 127) => Err("Administrator access was not given.".into()),
                _ => Err("The package manager could not install the update.".into()),
            }
        }
        Package::Other => unreachable!("has no file to download"),
    }
}
pub(super) fn replace_app(image: &Path, app: &Path) -> io::Result<()> {
    let mount = image.with_file_name("mount");
    fs::create_dir_all(&mount)?;
    // Copy next to the installed app, so putting it in place is a rename on one volume.
    let new = app.with_file_name(".Redan-update.app");
    let _ = fs::remove_dir_all(&new);
    run(quiet("/usr/bin/hdiutil")
        .args(["attach", "-readonly", "-nobrowse", "-mountpoint"])
        .args([&mount, image]))?;
    let copied = run(quiet("/usr/bin/ditto").args([&mount.join("Redan.app"), &new]));
    let _ = run(quiet("/usr/bin/hdiutil")
        .args(["detach", "-force"])
        .arg(&mount));
    let old = aside(app);
    let _ = fs::remove_dir_all(&old);
    copied.and_then(|_| swap(&new, app)).inspect_err(|_| {
        let _ = fs::remove_dir_all(&new);
    })?;
    let _ = fs::remove_dir_all(old);
    Ok(())
}
