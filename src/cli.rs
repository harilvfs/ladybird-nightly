use std::path::PathBuf;

use anyhow::{Result, bail};
use clap::builder::styling::{AnsiColor, Style};
use clap::{ArgGroup, Parser, Subcommand};

use crate::distro::NativePackage;

fn styles() -> clap::builder::Styles {
    clap::builder::Styles::styled()
        .header(Style::new().fg_color(Some(AnsiColor::Green.into())).bold())
        .usage(Style::new().fg_color(Some(AnsiColor::Green.into())).bold())
        .literal(Style::new().fg_color(Some(AnsiColor::Cyan.into())))
        .placeholder(Style::new().fg_color(Some(AnsiColor::Cyan.into())))
}

#[derive(Debug, Parser)]
#[command(
    name = "ladybird-nightly-installer",
    version,
    about = "Install unofficial Ladybird nightly builds",
    long_about = "\
Install unofficial Ladybird nightly builds.

Methods:
  distro package   .deb, .rpm or .pkg.tar.zst for this system
  AppImage         one portable file, nothing to install
  Flatpak          sandboxed build of the nightly bundle

Run without a subcommand for the interactive menu. The install\n\
subcommand picks the best method for this system unless a method\n\
flag is given.

Examples:
  ladybird-nightly-installer
  ladybird-nightly-installer install --yes
  ladybird-nightly-installer --appimage --dry-run
  ladybird-nightly-installer doctor
  ladybird-nightly-installer --uninstall --remove-installer",
    styles = styles(),
    group = ArgGroup::new("method").multiple(false)
)]
pub struct Cli {
    /// install, uninstall or inspect the system
    #[command(subcommand)]
    pub command: Option<Command>,

    /// install the Ubuntu 26.04 package
    #[arg(long, global = true, group = "method")]
    pub ubuntu: bool,

    /// install the Fedora 44 package
    #[arg(long, global = true, group = "method")]
    pub fedora: bool,

    /// install the openSUSE Tumbleweed package
    #[arg(long, global = true, group = "method")]
    pub opensuse: bool,

    /// install the Arch Linux package
    #[arg(long, global = true, group = "method")]
    pub archlinux: bool,

    /// install the AppImage instead of a distro package
    #[arg(long, global = true, group = "method")]
    pub appimage: bool,

    /// install the Flatpak instead of a distro package
    #[arg(long, global = true, group = "method")]
    pub flatpak: bool,

    /// remove a previous install (alias for the uninstall subcommand)
    #[arg(long, global = true)]
    pub uninstall: bool,

    /// remove the installer executable after uninstalling Ladybird Nightly
    #[arg(long, global = true)]
    pub remove_installer: bool,

    /// assume yes for confirmations and skip the interactive menu
    #[arg(long, short = 'y', global = true)]
    pub yes: bool,

    /// print the resolved method, release and URL without changing anything
    #[arg(long, global = true)]
    pub dry_run: bool,

    /// print the HTTP URLs and commands the installer runs
    #[arg(long, short = 'v', global = true)]
    pub verbose: bool,

    /// disable colored output
    #[arg(long, global = true)]
    pub no_color: bool,

    /// keep the AppImage in this directory instead of ~/.local/ladybird-nightly
    #[arg(long, value_name = "DIR", global = true)]
    pub install_dir: Option<PathBuf>,
}

#[derive(Debug, Subcommand, PartialEq, Eq)]
pub enum Command {
    /// install a nightly build, choosing the method automatically
    Install,
    /// remove a previous install
    Uninstall,
    /// show the detected distro, package manager, privileges and latest assets
    Doctor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NativeChoice {
    Ubuntu,
    Fedora,
    OpenSuse,
    Arch,
}

impl NativeChoice {
    pub fn package(self) -> NativePackage {
        match self {
            Self::Ubuntu => NativePackage::Deb,
            Self::Fedora => NativePackage::Dnf,
            Self::OpenSuse => NativePackage::Zypper,
            Self::Arch => NativePackage::Pacman,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Ubuntu => "Ubuntu 26.04",
            Self::Fedora => "Fedora 44",
            Self::OpenSuse => "openSUSE Tumbleweed",
            Self::Arch => "Arch Linux",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MethodChoice {
    Automatic,
    Native(NativeChoice),
    AppImage,
    Flatpak,
}

impl Cli {
    pub fn forced_choice(&self) -> Option<MethodChoice> {
        if self.ubuntu {
            Some(MethodChoice::Native(NativeChoice::Ubuntu))
        } else if self.fedora {
            Some(MethodChoice::Native(NativeChoice::Fedora))
        } else if self.opensuse {
            Some(MethodChoice::Native(NativeChoice::OpenSuse))
        } else if self.archlinux {
            Some(MethodChoice::Native(NativeChoice::Arch))
        } else if self.appimage {
            Some(MethodChoice::AppImage)
        } else if self.flatpak {
            Some(MethodChoice::Flatpak)
        } else {
            None
        }
    }

    pub fn has_method_flag(&self) -> bool {
        self.forced_choice().is_some()
    }

    pub fn validate(&self) -> Result<()> {
        let uninstall = self.uninstall || self.command == Some(Command::Uninstall);

        if self.remove_installer && !uninstall {
            bail!("--remove-installer requires --uninstall or the uninstall subcommand");
        }

        if uninstall && self.has_method_flag() {
            bail!("uninstall cannot be combined with an install method flag");
        }

        if uninstall && self.install_dir.is_some() {
            bail!("--install-dir is only used when installing the AppImage");
        }

        if self.command == Some(Command::Doctor) && self.has_method_flag() {
            bail!("doctor does not take an install method flag");
        }

        if self.command == Some(Command::Doctor) && self.install_dir.is_some() {
            bail!("--install-dir is only used when installing the AppImage");
        }

        if self.command == Some(Command::Install) && self.uninstall {
            bail!("--uninstall cannot be combined with the install subcommand");
        }

        if self.command == Some(Command::Doctor) && self.uninstall {
            bail!("--uninstall cannot be combined with the doctor subcommand");
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;

    #[test]
    fn rejects_two_method_flags() {
        let result = Cli::try_parse_from(["installer", "--appimage", "--flatpak"]);
        assert!(result.is_err());
    }

    #[test]
    fn accepts_each_method_flag() {
        for flag in ["--ubuntu", "--fedora", "--opensuse", "--archlinux", "--appimage", "--flatpak"]
        {
            let cli = Cli::try_parse_from(["installer", flag]).unwrap();
            assert!(cli.has_method_flag(), "{flag} was not recognized");
        }
    }

    #[test]
    fn uninstall_rejects_method_flags() {
        let cli = Cli::try_parse_from(["installer", "--uninstall", "--appimage"]).unwrap();
        assert!(cli.validate().is_err());
    }

    #[test]
    fn uninstall_rejects_other_subcommands() {
        let cli = Cli::try_parse_from(["installer", "doctor", "--uninstall"]).unwrap();
        assert!(cli.validate().is_err());
    }

    #[test]
    fn remove_installer_requires_uninstall() {
        let cli = Cli::try_parse_from(["installer", "--remove-installer"]).unwrap();
        assert!(cli.validate().is_err());
    }

    #[test]
    fn doctor_rejects_install_only_flags() {
        let cli =
            Cli::try_parse_from(["installer", "doctor", "--install-dir", "/tmp/ladybird"]).unwrap();
        assert!(cli.validate().is_err());
    }

    #[test]
    fn global_flags_work_after_the_install_subcommand() {
        let cli = Cli::try_parse_from(["installer", "install", "--archlinux"]).unwrap();
        assert_eq!(cli.forced_choice(), Some(MethodChoice::Native(NativeChoice::Arch)));
    }
}
