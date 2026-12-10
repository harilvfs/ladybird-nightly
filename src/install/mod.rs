use std::path::{Path, PathBuf};

use anyhow::Result;

use crate::releases::InstallMethod;

pub mod appimage;
pub mod flatpak;
pub mod native;

pub struct Installed {
    pub appimage: Option<PathBuf>,
}

pub fn install(
    file: &Path,
    method: InstallMethod,
    install_dir: Option<&Path>,
    verbose: bool,
) -> Result<Installed> {
    match method {
        InstallMethod::Deb | InstallMethod::Dnf | InstallMethod::Zypper | InstallMethod::Pacman => {
            native::install(file, method, verbose)?;
            Ok(Installed { appimage: None })
        }
        InstallMethod::AppImage => {
            let path = appimage::install(file, install_dir, verbose)?;
            Ok(Installed { appimage: Some(path) })
        }
        InstallMethod::Flatpak => {
            flatpak::install(file, verbose)?;
            Ok(Installed { appimage: None })
        }
    }
}
