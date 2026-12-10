use std::path::Path;

use anyhow::{Result, bail};

use crate::releases::InstallMethod;
use crate::system;

pub fn install(file: &Path, method: InstallMethod, verbose: bool) -> Result<String> {
    let (program, args) = match method {
        InstallMethod::Deb => ("apt-get", vec!["install", "-y"]),
        InstallMethod::Dnf => ("dnf", vec!["install", "-y"]),
        InstallMethod::Zypper => {
            ("zypper", vec!["--non-interactive", "install", "--allow-unsigned-rpm"])
        }
        InstallMethod::Pacman => ("pacman", vec!["-U", "--noconfirm"]),
        InstallMethod::AppImage | InstallMethod::Flatpak => {
            bail!("{} is not a distro package", method.label())
        }
    };

    if !system::command_exists(program) {
        bail!("{program} is required to install the {} package", method.label());
    }

    system::ensure_privileges(&format!("installing the {} package", method.label()))?;

    let mut arguments = args.into_iter().map(str::to_string).collect::<Vec<_>>();
    arguments.push(file.to_string_lossy().into_owned());

    system::run(program, &arguments, true, verbose)?;

    Ok(method.package_name().expect("native methods have a package name").to_string())
}
