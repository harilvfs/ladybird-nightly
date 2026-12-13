use anyhow::{Result, bail};

use crate::distro::Distro;
use crate::install::{appimage, flatpak};
use crate::releases::InstallMethod;
use crate::state::{self, InstallRecord};
use crate::system;

pub fn run(verbose: bool, remove_installer: bool) -> Result<()> {
    println!("Uninstalling Ladybird Nightly...");

    let record = match state::load() {
        Ok(record) => record,
        Err(error) => {
            eprintln!("warning: could not read the install record: {error:#}");
            None
        }
    };

    if let Some(record) = &record {
        remove_record(record, verbose)?;
    } else {
        remove_detected(verbose)?;
    }

    appimage::uninstall(record.as_ref().and_then(|r| r.appimage.as_deref()), verbose)?;
    state::clear()?;

    if remove_installer {
        let executable = std::env::current_exe()?;
        remove_installer_file(&executable)?;

        if let Some(home) = std::env::var_os("HOME") {
            remove_installer_file(
                &std::path::PathBuf::from(home).join(".local/bin/ladybird-nightly-installer"),
            )?;
        }
    }

    println!("Done.");
    Ok(())
}

fn remove_installer_file(path: &std::path::Path) -> Result<()> {
    match std::fs::remove_file(path) {
        Ok(()) => println!("Removed installer: {}", path.display()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => {
            return Err(anyhow::anyhow!("could not remove installer {}: {error}", path.display()));
        }
    }
    Ok(())
}

fn remove_record(record: &InstallRecord, verbose: bool) -> Result<()> {
    match record.method {
        InstallMethod::Deb | InstallMethod::Dnf | InstallMethod::Zypper | InstallMethod::Pacman => {
            if let Some(package) =
                record.package.as_deref().or_else(|| record.method.package_name())
                && package_installed(record.method, package)
            {
                remove_package(record.method, package, verbose)?;
            }
        }
        InstallMethod::Flatpak => flatpak::uninstall(verbose)?,
        InstallMethod::AppImage => {}
    }

    Ok(())
}

fn remove_detected(verbose: bool) -> Result<()> {
    let distro = Distro::detect();

    if let Some(package) = distro.native_package() {
        let method = package_manager_for_package(package);
        // the arch package is ladybird-nightly; do not remove the separately
        // packaged upstream ladybird by accident.
        let names: &[&str] = match package {
            crate::distro::NativePackage::Pacman => &["ladybird-nightly"],
            _ => &["ladybird-nightly", "ladybird"],
        };

        for name in names {
            if package_installed(method, name) {
                remove_package(method, name, verbose)?;
                break;
            }
        }
    }

    flatpak::uninstall(verbose)?;

    Ok(())
}

fn package_manager_for_package(package: crate::distro::NativePackage) -> InstallMethod {
    InstallMethod::from_package(package)
}

fn package_installed(method: InstallMethod, package: &str) -> bool {
    match method {
        InstallMethod::Deb => {
            system::output_trimmed("dpkg-query", &["-W", "-f=${db:Status-Status}", package])
                .as_deref()
                == Some("installed")
        }
        InstallMethod::Dnf | InstallMethod::Zypper => {
            system::output_success("rpm", &["-q", "--quiet", package])
        }
        InstallMethod::Pacman => system::output_success("pacman", &["-Qq", package]),
        InstallMethod::AppImage | InstallMethod::Flatpak => false,
    }
}

fn remove_package(method: InstallMethod, package: &str, verbose: bool) -> Result<()> {
    let (program, args) = match method {
        InstallMethod::Deb => ("apt-get", vec!["remove", "-y", package]),
        InstallMethod::Dnf => ("dnf", vec!["remove", "-y", package]),
        InstallMethod::Zypper => ("zypper", vec!["--non-interactive", "remove", package]),
        InstallMethod::Pacman => ("pacman", vec!["-R", "--noconfirm", package]),
        _ => bail!("{package} is not a distro package"),
    };

    if !system::command_exists(program) {
        bail!("{program} is not installed; remove {package} manually");
    }

    system::ensure_privileges(&format!("removing {package}"))?;

    let arguments = args.into_iter().map(str::to_string).collect::<Vec<_>>();
    system::run(program, &arguments, true, verbose)
}
