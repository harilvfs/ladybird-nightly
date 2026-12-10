use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use crate::releases::InstallMethod;
use crate::system;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct InstallRecord {
    pub format: u32,
    pub method: InstallMethod,
    pub package: Option<String>,
    pub tag: String,
    pub installed_at: u64,
    pub appimage: Option<PathBuf>,
}

impl InstallRecord {
    pub fn new(method: InstallMethod, tag: String, appimage: Option<PathBuf>) -> Self {
        Self {
            format: 1,
            method,
            package: method.package_name().map(str::to_string),
            tag,
            installed_at: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|duration| duration.as_secs())
                .unwrap_or_default(),
            appimage,
        }
    }
}

pub fn path() -> Result<PathBuf> {
    Ok(system::state_dir()?.join("install.json"))
}

pub fn load() -> Result<Option<InstallRecord>> {
    let path = path()?;
    if !path.exists() {
        return Ok(None);
    }

    let contents =
        fs::read_to_string(&path).with_context(|| format!("could not read {}", path.display()))?;
    let record = serde_json::from_str(&contents)
        .with_context(|| format!("could not parse {}", path.display()))?;
    Ok(Some(record))
}

pub fn save(record: &InstallRecord) -> Result<()> {
    let directory = system::state_dir()?;
    fs::create_dir_all(&directory)
        .with_context(|| format!("could not create {}", directory.display()))?;
    set_dir_permissions(&directory)?;

    let path = directory.join("install.json");
    let temporary = directory.join("install.json.tmp");
    let contents =
        serde_json::to_vec_pretty(record).context("could not encode the install record")?;

    fs::write(&temporary, contents)
        .with_context(|| format!("could not write {}", temporary.display()))?;
    set_file_permissions(&temporary)?;
    fs::rename(&temporary, &path)
        .with_context(|| format!("could not replace {}", path.display()))?;

    Ok(())
}

pub fn clear() -> Result<()> {
    let directory = system::state_dir()?;
    system::remove_file_if_exists(&directory.join("install.json"))?;
    system::remove_file_if_exists(&directory.join("install.json.tmp"))?;
    system::remove_dir_if_empty(&directory)?;
    Ok(())
}

#[cfg(unix)]
fn set_dir_permissions(path: &Path) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;

    fs::set_permissions(path, fs::Permissions::from_mode(0o700))
        .with_context(|| format!("could not set permissions on {}", path.display()))
}

#[cfg(unix)]
fn set_file_permissions(path: &Path) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;

    fs::set_permissions(path, fs::Permissions::from_mode(0o600))
        .with_context(|| format!("could not set permissions on {}", path.display()))
}

#[cfg(not(unix))]
fn set_dir_permissions(_path: &Path) -> Result<()> {
    Ok(())
}

#[cfg(not(unix))]
fn set_file_permissions(_path: &Path) -> Result<()> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn record_uses_the_package_name_from_the_method() {
        let record = InstallRecord::new(InstallMethod::Pacman, "packages-1-abc".to_string(), None);
        assert_eq!(record.package.as_deref(), Some("ladybird-nightly"));

        let record = InstallRecord::new(InstallMethod::Deb, "packages-1-abc".to_string(), None);
        assert_eq!(record.package.as_deref(), Some("ladybird"));

        let record =
            InstallRecord::new(InstallMethod::AppImage, "packages-1-abc".to_string(), None);
        assert_eq!(record.package, None);
    }

    #[test]
    fn record_round_trips_through_json() {
        let record = InstallRecord::new(
            InstallMethod::AppImage,
            "packages-20261207-abcdef1".to_string(),
            Some(PathBuf::from("/home/user/.local/ladybird-nightly/ladybird.AppImage")),
        );
        let encoded = serde_json::to_string(&record).unwrap();
        let decoded: InstallRecord = serde_json::from_str(&encoded).unwrap();
        assert_eq!(decoded, record);
    }
}
