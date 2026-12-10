use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};

use crate::system;

const ICON: &[u8] = include_bytes!("../../icons/ladybird.png");

pub fn install(downloaded: &Path, install_dir: Option<&Path>, verbose: bool) -> Result<PathBuf> {
    let install_dir = match install_dir {
        Some(directory) => directory.to_path_buf(),
        None => system::default_appimage_dir()?,
    };
    fs::create_dir_all(&install_dir)
        .with_context(|| format!("could not create {}", install_dir.display()))?;

    let target = install_dir.join("ladybird.AppImage");
    if target.exists() {
        fs::remove_file(&target)
            .with_context(|| format!("could not replace {}", target.display()))?;
    }

    fs::copy(downloaded, &target).with_context(|| {
        format!("could not copy the AppImage from {} to {}", downloaded.display(), target.display())
    })?;
    fs::set_permissions(&target, fs::Permissions::from_mode(0o755))
        .with_context(|| format!("could not make {} executable", target.display()))?;

    let target = fs::canonicalize(&target)
        .with_context(|| format!("could not resolve {}", target.display()))?;

    install_launcher(&target, verbose)?;
    install_desktop_entry(&target)?;
    install_icon()?;

    if verbose {
        eprintln!("installed AppImage at {}", target.display());
    }

    Ok(target)
}

fn install_launcher(target: &Path, verbose: bool) -> Result<()> {
    let bin_dir = system::local_bin_dir()?;
    fs::create_dir_all(&bin_dir)
        .with_context(|| format!("could not create {}", bin_dir.display()))?;

    let link = bin_dir.join("ladybird");
    if let Ok(metadata) = fs::symlink_metadata(&link) {
        if metadata.file_type().is_symlink() {
            fs::remove_file(&link)
                .with_context(|| format!("could not replace {}", link.display()))?;
        } else {
            bail!(
                "{} already exists and is not a symlink; remove it or use --install-dir",
                link.display()
            );
        }
    }

    std::os::unix::fs::symlink(target, &link)
        .with_context(|| format!("could not create {}", link.display()))?;

    if verbose {
        eprintln!("linked {} -> {}", link.display(), target.display());
    }

    Ok(())
}

fn install_desktop_entry(target: &Path) -> Result<()> {
    let directory = system::applications_dir()?;
    fs::create_dir_all(&directory)
        .with_context(|| format!("could not create {}", directory.display()))?;

    let exec = quote_exec(target);
    let contents = format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name=Ladybird Nightly\n\
         Comment=Unofficial Ladybird nightly browser\n\
         Exec={exec} %U\n\
         Icon=ladybird-nightly\n\
         Terminal=false\n\
         Categories=Network;WebBrowser;\n\
         MimeType=text/html;x-scheme-handler/http;x-scheme-handler/https;\n"
    );

    let path = directory.join("ladybird-nightly.desktop");
    fs::write(&path, contents).with_context(|| format!("could not write {}", path.display()))?;

    Ok(())
}

fn install_icon() -> Result<()> {
    let directory = system::icon_dir()?;
    fs::create_dir_all(&directory)
        .with_context(|| format!("could not create {}", directory.display()))?;

    let path = directory.join("ladybird-nightly.png");
    fs::write(&path, ICON).with_context(|| format!("could not write {}", path.display()))?;

    Ok(())
}

pub fn uninstall(appimage: Option<&Path>, verbose: bool) -> Result<()> {
    let target = match appimage {
        Some(path) => path.to_path_buf(),
        None => system::default_appimage_dir()?.join("ladybird.AppImage"),
    };

    system::remove_file_if_exists(&target)?;

    let link = system::local_bin_dir()?.join("ladybird");
    remove_owned_symlink(&link, &target)?;

    let legacy_link = system::local_bin_dir()?.join("lb");
    remove_ladybird_symlink(&legacy_link)?;

    system::remove_file_if_exists(&system::applications_dir()?.join("ladybird-nightly.desktop"))?;
    system::remove_file_if_exists(&system::icon_dir()?.join("ladybird-nightly.png"))?;
    system::remove_file_if_exists(&system::icon_dir()?.join("ladybird.png"))?;
    system::remove_file_if_exists(
        &system::legacy_scalable_icon_dir()?.join("ladybird-nightly.svg"),
    )?;

    if let Some(directory) = target.parent() {
        system::remove_dir_if_empty(directory)?;
    }

    if verbose {
        eprintln!("removed AppImage files for {}", target.display());
    }

    Ok(())
}

fn remove_owned_symlink(link: &Path, target: &Path) -> Result<()> {
    let Ok(metadata) = fs::symlink_metadata(link) else {
        return Ok(());
    };
    if !metadata.file_type().is_symlink() {
        return Ok(());
    }

    let Ok(destination) = fs::read_link(link) else {
        return Ok(());
    };
    let destination = if destination.is_absolute() {
        destination
    } else {
        link.parent().map(|parent| parent.join(&destination)).unwrap_or(destination)
    };

    if destination == target {
        system::remove_file_if_exists(link)?;
    }

    Ok(())
}

fn remove_ladybird_symlink(link: &Path) -> Result<()> {
    let Ok(metadata) = fs::symlink_metadata(link) else {
        return Ok(());
    };
    if !metadata.file_type().is_symlink() {
        return Ok(());
    }

    let Ok(destination) = fs::read_link(link) else {
        return Ok(());
    };

    if destination.to_string_lossy().to_ascii_lowercase().contains("ladybird") {
        system::remove_file_if_exists(link)?;
    }

    Ok(())
}

fn quote_exec(path: &Path) -> String {
    let value = path.to_string_lossy();
    format!("\"{}\"", value.replace('\\', "\\\\").replace('"', "\\\""))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quotes_paths_for_desktop_exec() {
        assert_eq!(
            quote_exec(Path::new("/home/user/Applications/Ladybird.AppImage")),
            "\"/home/user/Applications/Ladybird.AppImage\""
        );
        assert_eq!(
            quote_exec(Path::new("/home/user/My Browsers/Ladybird.AppImage")),
            "\"/home/user/My Browsers/Ladybird.AppImage\""
        );
    }
}
