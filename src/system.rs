use std::env;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use anyhow::{Context, Result, bail};

pub fn is_root() -> bool {
    // safety: geteuid has no preconditions and does not allocate.
    unsafe { libc::geteuid() == 0 }
}

pub fn command_path(name: &str) -> Option<PathBuf> {
    let path = env::var_os("PATH")?;
    env::split_paths(&path).map(|dir| dir.join(name)).find(|candidate| is_executable(candidate))
}

pub fn command_exists(name: &str) -> bool {
    command_path(name).is_some()
}

pub fn sudo_exists() -> bool {
    command_exists("sudo")
}

pub fn ensure_privileges(context: &str) -> Result<()> {
    if is_root() || sudo_exists() {
        return Ok(());
    }

    bail!(
        "{context} needs root or sudo, and neither is available. \
         Try the AppImage or Flatpak build instead."
    )
}

pub fn run(program: &str, args: &[String], elevated: bool, verbose: bool) -> Result<()> {
    let mut command = command_for(program, args, elevated);
    if verbose {
        eprintln!("running: {command:?}");
    }

    let status = command.status().with_context(|| format!("could not run {program}"))?;

    if !status.success() {
        bail!("{program} failed with {status}");
    }

    Ok(())
}

pub fn output(program: &str, args: &[&str]) -> Result<Output> {
    Command::new(program).args(args).output().with_context(|| format!("could not run {program}"))
}

pub fn output_success(program: &str, args: &[&str]) -> bool {
    Command::new(program)
        .args(args)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map(|status| status.success())
        .unwrap_or(false)
}

pub fn output_trimmed(program: &str, args: &[&str]) -> Option<String> {
    let output = output(program, args).ok()?;
    if !output.status.success() {
        return None;
    }

    Some(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

pub fn home_dir() -> Result<PathBuf> {
    dirs::home_dir().context("could not find the home directory")
}

pub fn state_dir() -> Result<PathBuf> {
    if let Some(value) = env::var_os("XDG_STATE_HOME") {
        let path = PathBuf::from(value);
        if path.is_absolute() {
            return Ok(path.join("ladybird-nightly"));
        }
    }

    Ok(home_dir()?.join(".local/state/ladybird-nightly"))
}

pub fn default_appimage_dir() -> Result<PathBuf> {
    Ok(home_dir()?.join(".local/ladybird-nightly"))
}

pub fn local_bin_dir() -> Result<PathBuf> {
    Ok(home_dir()?.join(".local/bin"))
}

pub fn applications_dir() -> Result<PathBuf> {
    Ok(home_dir()?.join(".local/share/applications"))
}

pub fn icon_dir() -> Result<PathBuf> {
    Ok(home_dir()?.join(".local/share/icons/hicolor/256x256/apps"))
}

pub fn legacy_scalable_icon_dir() -> Result<PathBuf> {
    Ok(home_dir()?.join(".local/share/icons/hicolor/scalable/apps"))
}

fn command_for(program: &str, args: &[String], elevated: bool) -> Command {
    if elevated && !is_root() {
        let mut command = Command::new("sudo");
        command.arg(program);
        command.args(args);
        command
    } else {
        let mut command = Command::new(program);
        command.args(args);
        command
    }
}

fn is_executable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;

    path.metadata()
        .map(|metadata| metadata.is_file() && metadata.permissions().mode() & 0o111 != 0)
        .unwrap_or(false)
}

pub fn remove_file_if_exists(path: &Path) -> Result<()> {
    match std::fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error).with_context(|| format!("could not remove {}", path.display())),
    }
}

pub fn remove_dir_if_empty(path: &Path) -> Result<()> {
    match std::fs::remove_dir(path) {
        Ok(()) => Ok(()),
        Err(error)
            if matches!(
                error.kind(),
                std::io::ErrorKind::NotFound | std::io::ErrorKind::DirectoryNotEmpty
            ) =>
        {
            Ok(())
        }
        Err(error) => Err(error).with_context(|| format!("could not remove {}", path.display())),
    }
}

pub fn os_str(value: &str) -> &OsStr {
    OsStr::new(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_commands_on_path() {
        assert!(command_exists("sh"));
        assert!(!command_exists("definitely-not-a-real-command-xyz"));
    }
}
