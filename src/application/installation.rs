//! Safe removal of RKO binaries installed by the project installers.
#[cfg(windows)]
use std::process::Command;
use std::{
    fs, io,
    path::{Path, PathBuf},
};

use serde::Deserialize;

const MANIFEST: &str = "rko.install.toml";

#[derive(Deserialize)]
struct InstallManifest {
    method: String,
    binary: String,
}

/// Locate an installer-managed RKO executable and its sidecar manifest.
pub fn managed_install(current: &Path) -> io::Result<(PathBuf, PathBuf)> {
    let current = current.canonicalize()?;
    let expected_name = executable_name();
    if current.file_name().and_then(|name| name.to_str()) != Some(expected_name) {
        return Err(unmanaged_error(current.parent()));
    }
    let parent = current.parent().ok_or_else(|| unmanaged_error(None))?;
    let manifest = parent.join(MANIFEST);
    if manifest.is_file() {
        let content = fs::read_to_string(&manifest)?;
        let parsed: InstallManifest = toml::from_str(&content)
            .map_err(|_| io::Error::other("RKO install manifest is invalid."))?;
        if parsed.method != "managed" || parsed.binary != expected_name {
            return Err(io::Error::other(
                "RKO install manifest does not match this executable.",
            ));
        }
        return Ok((current, manifest));
    }
    if is_legacy_default_install(parent) {
        return Ok((current, manifest));
    }
    Err(unmanaged_error(Some(parent)))
}

/// Remove only the installed executable and its installer manifest.
pub fn remove_managed(current: &Path) -> io::Result<()> {
    let (binary, manifest) = managed_install(current)?;
    #[cfg(not(windows))]
    {
        remove_install_files(&binary, &manifest)
    }
    #[cfg(windows)]
    {
        // Windows keeps the running executable open. A detached PowerShell
        // process waits for this CLI to exit, then removes only these files.
        let quote = |path: &Path| format!("'{}'", path.display().to_string().replace('\'', "''"));
        let script = format!(
            "Wait-Process -Id {}; Remove-Item -LiteralPath {} -Force; if (Test-Path -LiteralPath {}) {{ Remove-Item -LiteralPath {} -Force }}",
            std::process::id(),
            quote(&binary),
            quote(&manifest),
            quote(&manifest),
        );
        let encoded = encode_powershell(&script);
        Command::new("powershell.exe")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-WindowStyle",
                "Hidden",
                "-EncodedCommand",
                &encoded,
            ])
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()?;
        Ok(())
    }
}

pub fn executable_name() -> &'static str {
    if cfg!(windows) { "rko.exe" } else { "rko" }
}

fn unmanaged_error(parent: Option<&Path>) -> io::Error {
    let message = if parent.is_some_and(cargo_bin_folder) {
        "This RKO was installed with Cargo. Use `cargo uninstall tko`."
    } else {
        "This RKO is not managed by the RKO installer."
    };
    io::Error::other(message)
}

fn cargo_bin_folder(path: &Path) -> bool {
    path.file_name().is_some_and(|name| name == "bin")
        && path
            .parent()
            .is_some_and(|parent| parent.file_name().is_some_and(|name| name == ".cargo"))
}

#[cfg(not(windows))]
fn remove_install_files(binary: &Path, manifest: &Path) -> io::Result<()> {
    fs::remove_file(binary)?;
    if manifest.is_file() {
        fs::remove_file(manifest)?;
    }
    Ok(())
}

fn is_legacy_default_install(parent: &Path) -> bool {
    if std::env::var_os("RKO_INSTALL_DIR")
        .map(PathBuf::from)
        .and_then(|path| path.canonicalize().ok())
        .is_some_and(|path| path == parent)
    {
        return true;
    }
    if cfg!(windows) {
        std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .is_some_and(|root| parent == root.join("rko").join("bin"))
    } else {
        std::env::var_os("HOME")
            .map(PathBuf::from)
            .is_some_and(|root| parent == root.join(".local").join("bin"))
    }
}

#[cfg(windows)]
fn encode_powershell(script: &str) -> String {
    use base64::Engine;
    use std::os::windows::ffi::OsStrExt;
    let bytes = std::ffi::OsStr::new(script)
        .encode_wide()
        .flat_map(u16::to_le_bytes)
        .collect::<Vec<_>>();
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

#[cfg(test)]
mod tests {
    use super::{MANIFEST, executable_name, managed_install};
    use std::fs;

    #[cfg(not(windows))]
    #[test]
    fn removing_installation_preserves_unrelated_files() {
        let fixture = tempfile::tempdir().unwrap();
        let binary = fixture.path().join(executable_name());
        let manifest = fixture.path().join(MANIFEST);
        let unrelated = fixture.path().join("notes.txt");
        fs::write(&binary, "binary").unwrap();
        fs::write(&manifest, "method = \"managed\"\nbinary = \"rko\"\n").unwrap();
        fs::write(&unrelated, "keep me").unwrap();
        super::remove_install_files(&binary, &manifest).unwrap();
        assert!(!binary.exists());
        assert!(!manifest.exists());
        assert_eq!(fs::read_to_string(unrelated).unwrap(), "keep me");
    }

    #[test]
    fn only_manifested_rko_binary_is_considered_managed() {
        let fixture = tempfile::tempdir().unwrap();
        let binary = fixture.path().join(executable_name());
        fs::write(&binary, "binary").unwrap();
        let manifest = fixture.path().join(MANIFEST);
        fs::write(
            &manifest,
            format!("method = \"managed\"\nbinary = \"{}\"\n", executable_name()),
        )
        .unwrap();
        assert!(managed_install(&binary).is_ok());

        fs::write(&manifest, "method = \"managed\"\nbinary = \"other\"\n").unwrap();
        assert!(managed_install(&binary).is_err());
    }

    #[test]
    fn unmanifested_nonstandard_binary_is_not_removable() {
        let fixture = tempfile::tempdir().unwrap();
        let binary = fixture.path().join(executable_name());
        fs::write(&binary, "binary").unwrap();
        assert!(managed_install(&binary).is_err());
        assert!(binary.exists());
    }
}
