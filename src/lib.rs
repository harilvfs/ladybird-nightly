pub mod cli;
pub mod distro;
pub mod http;
pub mod install;
pub mod releases;
pub mod state;
pub mod system;
pub mod ui;
pub mod uninstall;

use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Result, bail};

use crate::cli::{Cli, Command, MethodChoice, NativeChoice};
use crate::distro::{Distro, NativePackage};
use crate::http::Http;
use crate::releases::{InstallMethod, Remote, Resolver, Target};
use crate::state::InstallRecord;
use crate::ui::Action;

pub const REPO: &str = "harilvfs/ladybird-nightly";

pub fn run(cli: Cli) -> Result<()> {
    if cli.no_color || std::env::var_os("NO_COLOR").is_some() {
        console::set_colors_enabled(false);
    }

    cli.validate()?;

    if cli.uninstall || cli.command == Some(Command::Uninstall) {
        return uninstall::run(cli.verbose, cli.remove_installer);
    }

    if cli.command == Some(Command::Doctor) {
        return doctor(&cli);
    }

    ensure_platform()?;

    let interactive = ui::is_interactive();
    let mut choice = initial_choice(&cli, interactive)?;

    if choice.is_none() {
        ui::print_banner();

        loop {
            match ui::choose_action()? {
                Action::Install(selected) => {
                    choice = Some(selected);
                    break;
                }
                Action::Uninstall => return uninstall::run(cli.verbose, false),
                Action::Doctor => {
                    doctor(&cli)?;
                    if !ui::after_doctor()? {
                        return Ok(());
                    }
                }
                Action::Quit => return Ok(()),
            }
        }
    }

    let choice = choice.expect("a method was selected");
    if cli.install_dir.is_some() && choice != MethodChoice::AppImage {
        bail!("--install-dir can only be used with the AppImage method");
    }

    let distro = Distro::detect();
    let targets = targets_for(choice, &distro, cli.verbose)?;
    let http = Http::new(cli.verbose, interactive);
    let resolver = Resolver::new(&http, REPO);
    let resolved = resolver.resolve(&targets, cli.verbose)?;

    ensure_prerequisites(resolved.method, cli.dry_run)?;
    ui::print_plan(&resolved, cli.dry_run);

    if cli.dry_run {
        return Ok(());
    }

    if !cli.yes {
        if !interactive {
            bail!("refusing to install without confirmation; pass --yes");
        }
        if !ui::confirm()? {
            ui::print_cancelled();
            return Ok(());
        }
    }

    let temporary = tempfile::tempdir()?;
    let package = temporary.path().join(&resolved.asset_name);
    http.download(&resolved.url, &package, &resolved.asset_name)?;

    let installed =
        install::install(&package, resolved.method, cli.install_dir.as_deref(), cli.verbose)?;

    let record =
        InstallRecord::new(resolved.method, resolved.tag.tag.clone(), installed.appimage.clone());
    if let Err(error) = state::save(&record) {
        eprintln!("warning: the install finished but the record could not be saved: {error:#}");
    }

    ui::print_done(&resolved, installed.appimage.as_deref());

    Ok(())
}

fn initial_choice(cli: &Cli, interactive: bool) -> Result<Option<MethodChoice>> {
    if let Some(choice) = cli.forced_choice() {
        return Ok(Some(choice));
    }

    if cli.yes || cli.command == Some(Command::Install) {
        return Ok(Some(MethodChoice::Automatic));
    }

    if !interactive {
        bail!("no terminal is available for the menu; use --yes with an install method");
    }

    Ok(None)
}

fn ensure_platform() -> Result<()> {
    if std::env::consts::OS != "linux" {
        bail!("only Linux is supported, not {}", std::env::consts::OS);
    }

    if std::env::consts::ARCH != "x86_64" {
        bail!("only x86_64 is supported, not {}", std::env::consts::ARCH);
    }

    Ok(())
}

fn targets_for(choice: MethodChoice, distro: &Distro, verbose: bool) -> Result<Vec<Target>> {
    match choice {
        MethodChoice::Automatic => {
            let mut targets = Vec::new();

            if let Some(package) = distro.native_package() {
                if system::command_exists(package.manager())
                    && (system::is_root() || system::sudo_exists())
                {
                    targets.push(Target::native(package));
                } else if verbose {
                    eprintln!(
                        "{} is not usable here; falling back to the AppImage",
                        package.label()
                    );
                }
            }

            targets.push(Target::appimage());
            targets.push(Target::flatpak());
            Ok(targets)
        }
        MethodChoice::Native(native) => {
            let package = native.package();
            if !system::command_exists(package.manager()) {
                bail!(
                    "--{} needs {}, which is not installed",
                    native_flag(native),
                    package.manager()
                );
            }
            Ok(vec![Target::native(package)])
        }
        MethodChoice::AppImage => Ok(vec![Target::appimage()]),
        MethodChoice::Flatpak => {
            if !system::command_exists("flatpak") {
                bail!("flatpak is required for --flatpak");
            }
            Ok(vec![Target::flatpak()])
        }
    }
}

fn native_flag(native: NativeChoice) -> &'static str {
    match native {
        NativeChoice::Ubuntu => "ubuntu",
        NativeChoice::Fedora => "fedora",
        NativeChoice::OpenSuse => "opensuse",
        NativeChoice::Arch => "archlinux",
    }
}

fn ensure_prerequisites(method: InstallMethod, dry_run: bool) -> Result<()> {
    match method {
        InstallMethod::Deb | InstallMethod::Dnf | InstallMethod::Zypper | InstallMethod::Pacman => {
            let program = match method {
                InstallMethod::Deb => "apt-get",
                InstallMethod::Dnf => "dnf",
                InstallMethod::Zypper => "zypper",
                InstallMethod::Pacman => "pacman",
                _ => unreachable!(),
            };
            if !system::command_exists(program) {
                bail!("{program} is required to install the {} package", method.label());
            }
            if !dry_run {
                system::ensure_privileges(&format!("installing the {} package", method.label()))?;
            }
        }
        InstallMethod::Flatpak => {
            if !system::command_exists("flatpak") {
                bail!("flatpak is required for the Flatpak build");
            }
        }
        InstallMethod::AppImage => {}
    }

    Ok(())
}

pub fn doctor(cli: &Cli) -> Result<()> {
    let distro = Distro::detect();

    println!("OS: {}", distro.display_name());
    println!("Architecture: {}", std::env::consts::ARCH);
    println!(
        "ID: {} (ID_LIKE: {})",
        if distro.id.is_empty() { "unknown" } else { &distro.id },
        if distro.id_like.is_empty() { "none" } else { &distro.id_like }
    );

    match distro.native_package() {
        Some(package) => println!("Native package: {}", package.label()),
        None => println!("Native package: none for this distro, use the AppImage or Flatpak"),
    }

    println!();
    println!("Package managers:");
    for package in
        [NativePackage::Deb, NativePackage::Dnf, NativePackage::Zypper, NativePackage::Pacman]
    {
        match system::command_path(package.manager()) {
            Some(path) => println!("  {}: {}", package.manager(), path.display()),
            None => println!("  {}: not found", package.manager()),
        }
    }

    println!();
    println!(
        "Privileges: {}",
        if system::is_root() {
            "running as root"
        } else if system::sudo_exists() {
            "sudo available"
        } else {
            "no root and no sudo"
        }
    );
    println!(
        "Flatpak: {}",
        system::command_path("flatpak")
            .map(|path| path.display().to_string())
            .unwrap_or_else(|| "not found".to_string())
    );

    match state::load() {
        Ok(Some(record)) => {
            println!();
            println!("Install record: {}", state::path()?.display());
            println!("  method: {}", record.method.label());
            println!("  package: {}", record.package.as_deref().unwrap_or("none"));
            println!("  tag: {}", record.tag);
            println!("  installed: {}", format_timestamp(record.installed_at));
            if let Some(appimage) = record.appimage {
                println!("  appimage: {}", appimage.display());
            }
        }
        Ok(None) => println!("\nInstall record: none"),
        Err(error) => println!("\nInstall record: could not read: {error:#}"),
    }

    println!();
    println!("Release feed:");
    let http = Http::new(cli.verbose, false);
    match http.get_text(&releases::feed_url(REPO)) {
        Ok(feed) => match releases::parse_tags(&feed) {
            Ok(tags) if tags.is_empty() => println!("  no packages-* releases found"),
            Ok(tags) => {
                println!("  {} package release(s)", tags.len());
                println!("  newest: {}", tags[0].tag);
            }
            Err(error) => println!("  could not parse: {error:#}"),
        },
        Err(error) => println!("  could not reach GitHub: {error:#}"),
    }

    Ok(())
}

fn format_timestamp(seconds: u64) -> String {
    if seconds == 0 {
        return "unknown".to_string();
    }

    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or_default();
    let age = now.saturating_sub(seconds);

    if age < 60 {
        format!("{age} second(s) ago")
    } else if age < 3600 {
        format!("{} minute(s) ago", age / 60)
    } else if age < 86_400 {
        format!("{} hour(s) ago", age / 3600)
    } else {
        format!("{} day(s) ago", age / 86_400)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;

    #[test]
    fn explicit_install_chooses_automatic_without_a_terminal() {
        let cli = Cli::try_parse_from(["installer", "install"]).unwrap();
        assert_eq!(initial_choice(&cli, false).unwrap(), Some(MethodChoice::Automatic));
    }

    #[test]
    fn bare_invocation_without_a_terminal_asks_for_yes() {
        let cli = Cli::try_parse_from(["installer"]).unwrap();
        assert!(initial_choice(&cli, false).is_err());
    }

    #[test]
    fn bare_invocation_opens_the_menu_on_a_terminal() {
        let cli = Cli::try_parse_from(["installer"]).unwrap();
        assert_eq!(initial_choice(&cli, true).unwrap(), None);
    }

    #[test]
    fn forced_method_beats_the_install_subcommand() {
        let cli = Cli::try_parse_from(["installer", "install", "--appimage"]).unwrap();
        assert_eq!(initial_choice(&cli, true).unwrap(), Some(MethodChoice::AppImage));
    }

    #[test]
    fn automatic_targets_include_fallbacks() {
        let distro = Distro::from_os_release("ID=debian\nVERSION_ID=13\n");
        let targets = targets_for(MethodChoice::Automatic, &distro, false).unwrap();
        assert_eq!(targets[0].method, InstallMethod::AppImage);
        assert_eq!(targets[1].method, InstallMethod::Flatpak);
    }

    #[test]
    fn forced_appimage_has_one_target() {
        let distro = Distro::default();
        let targets = targets_for(MethodChoice::AppImage, &distro, false).unwrap();
        assert_eq!(targets.len(), 1);
        assert_eq!(targets[0].method, InstallMethod::AppImage);
    }
}
