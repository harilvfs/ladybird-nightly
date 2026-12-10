use std::path::Path;

use anyhow::{Result, bail};

use crate::system;

pub const APP_ID: &str = "org.ladybird.Ladybird";
const FLATHUB: &str = "https://dl.flathub.org/repo/flathub.flatpakrepo";

pub fn install(file: &Path, verbose: bool) -> Result<()> {
    if !system::command_exists("flatpak") {
        bail!("flatpak is required to install the Flatpak build");
    }

    system::run(
        "flatpak",
        &[
            "remote-add".to_string(),
            "--user".to_string(),
            "--if-not-exists".to_string(),
            "flathub".to_string(),
            FLATHUB.to_string(),
        ],
        false,
        verbose,
    )?;

    system::run(
        "flatpak",
        &[
            "install".to_string(),
            "--user".to_string(),
            "--noninteractive".to_string(),
            "-y".to_string(),
            file.to_string_lossy().into_owned(),
        ],
        false,
        verbose,
    )?;

    Ok(())
}

pub fn installed() -> bool {
    system::command_exists("flatpak")
        && system::output_success("flatpak", &["info", "--user", APP_ID])
}

pub fn uninstall(verbose: bool) -> Result<()> {
    if !system::command_exists("flatpak") || !installed() {
        return Ok(());
    }

    system::run(
        "flatpak",
        &[
            "uninstall".to_string(),
            "--user".to_string(),
            "--noninteractive".to_string(),
            "-y".to_string(),
            APP_ID.to_string(),
        ],
        false,
        verbose,
    )
}
