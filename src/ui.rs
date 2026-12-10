use std::fmt;
use std::io::IsTerminal;

use anyhow::{Context, Result};
use console::style;
use inquire::ui::{Attributes, Color, RenderConfig, StyleSheet, Styled};
use inquire::{Confirm, InquireError, Select};

use crate::cli::{MethodChoice, NativeChoice};
use crate::releases::Resolved;

pub enum Action {
    Install(MethodChoice),
    Uninstall,
    Doctor,
    Quit,
}

pub fn is_interactive() -> bool {
    std::io::stdin().is_terminal() && std::io::stdout().is_terminal()
}

pub fn print_banner() {
    println!();
    println!("{}", style("Ladybird Nightly").cyan().bold());
    println!("{}", style("Unofficial nightly builds for Linux").dim());
    println!();
    println!(
        "{} {}",
        style("Warning:").red().bold(),
        style("Ladybird is alpha software under active development.").yellow()
    );
    println!("{}", style("It is meant for developer use and may be unstable.").yellow());
    println!();
    println!(
        "{}",
        style("This project is unofficial and not affiliated with the Ladybird developers.")
    );
    println!("{}", style("https://github.com/harilvfs/ladybird-nightly").cyan().underlined());
    println!();
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum MenuOption {
    Automatic,
    NativePackage,
    AppImage,
    Flatpak,
    Uninstall,
    Doctor,
    Quit,
}

impl MenuOption {
    const ALL: [Self; 7] = [
        Self::Automatic,
        Self::NativePackage,
        Self::AppImage,
        Self::Flatpak,
        Self::Uninstall,
        Self::Doctor,
        Self::Quit,
    ];

    fn label(self) -> &'static str {
        match self {
            Self::Automatic => "Install (automatic)",
            Self::NativePackage => "Choose a distro package",
            Self::AppImage => "Install AppImage",
            Self::Flatpak => "Install Flatpak",
            Self::Uninstall => "Uninstall",
            Self::Doctor => "Check system",
            Self::Quit => "Quit",
        }
    }
}

impl fmt::Display for MenuOption {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.label())
    }
}

pub fn choose_action() -> Result<Action> {
    loop {
        let choice = Select::new("What do you want to do?", MenuOption::ALL.to_vec())
            .with_render_config(render_config())
            .with_help_message("Use the arrow keys and Enter")
            .prompt();

        let choice = match prompt(choice)? {
            Some(choice) => choice,
            None => return Ok(Action::Quit),
        };

        match choice {
            MenuOption::Automatic => return Ok(Action::Install(MethodChoice::Automatic)),
            MenuOption::NativePackage => {
                if let Some(native) = choose_native()? {
                    return Ok(Action::Install(MethodChoice::Native(native)));
                }
            }
            MenuOption::AppImage => return Ok(Action::Install(MethodChoice::AppImage)),
            MenuOption::Flatpak => return Ok(Action::Install(MethodChoice::Flatpak)),
            MenuOption::Uninstall => return Ok(Action::Uninstall),
            MenuOption::Doctor => return Ok(Action::Doctor),
            MenuOption::Quit => return Ok(Action::Quit),
        }
    }
}

#[derive(Clone, Copy)]
enum NativeOption {
    Ubuntu,
    Fedora,
    OpenSuse,
    Arch,
    Back,
}

impl NativeOption {
    const ALL: [Self; 5] = [Self::Ubuntu, Self::Fedora, Self::OpenSuse, Self::Arch, Self::Back];

    fn label(self) -> &'static str {
        match self {
            Self::Ubuntu => "Ubuntu 26.04",
            Self::Fedora => "Fedora 44",
            Self::OpenSuse => "openSUSE Tumbleweed",
            Self::Arch => "Arch Linux",
            Self::Back => "Back",
        }
    }
}

impl fmt::Display for NativeOption {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.label())
    }
}

fn choose_native() -> Result<Option<NativeChoice>> {
    let choice = Select::new("Which distro package?", NativeOption::ALL.to_vec())
        .with_render_config(render_config())
        .with_help_message("Back returns to the main menu")
        .prompt();

    Ok(match prompt(choice)? {
        Some(NativeOption::Ubuntu) => Some(NativeChoice::Ubuntu),
        Some(NativeOption::Fedora) => Some(NativeChoice::Fedora),
        Some(NativeOption::OpenSuse) => Some(NativeChoice::OpenSuse),
        Some(NativeOption::Arch) => Some(NativeChoice::Arch),
        Some(NativeOption::Back) | None => None,
    })
}

#[derive(Clone, Copy)]
enum AfterDoctor {
    Back,
    Quit,
}

impl AfterDoctor {
    const ALL: [Self; 2] = [Self::Back, Self::Quit];

    fn label(self) -> &'static str {
        match self {
            Self::Back => "Back",
            Self::Quit => "Quit",
        }
    }
}

impl fmt::Display for AfterDoctor {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.label())
    }
}

pub fn after_doctor() -> Result<bool> {
    println!();
    let choice = Select::new("What next?", AfterDoctor::ALL.to_vec())
        .with_render_config(render_config())
        .with_help_message("Back returns to the main menu")
        .prompt();

    Ok(match prompt(choice)? {
        Some(AfterDoctor::Back) => true,
        Some(AfterDoctor::Quit) | None => false,
    })
}

pub fn confirm() -> Result<bool> {
    let answer = Confirm::new("Proceed with the installation?")
        .with_render_config(render_config())
        .with_default(false)
        .with_help_message("No changes are made until you confirm")
        .prompt();

    Ok(prompt(answer)?.unwrap_or(false))
}

pub fn print_plan(resolved: &Resolved, dry_run: bool) {
    println!();
    println!("{} {}", style("Method:").bold(), style(resolved.method.label()).cyan());
    println!("{} {}", style("Release:").bold(), style(&resolved.tag.tag).cyan());
    println!("{} {}", style("Asset:").bold(), resolved.asset_name);
    println!("{} {}", style("Source:").bold(), resolved.url);
    if dry_run {
        println!();
        println!("{}", style("Dry run: nothing was changed.").yellow());
    }
    println!();
}

pub fn print_done(resolved: &Resolved, appimage: Option<&std::path::Path>) {
    println!();
    println!("{} {}", style("Installed:").green().bold(), resolved.method.label());
    println!("{} {}", style("Release:").bold(), resolved.tag.tag);
    if let Some(path) = appimage {
        println!("{} {}", style("AppImage:").bold(), path.display());
    }
    println!();
    println!("Run {} to start the browser.", style("ladybird").cyan());
}

pub fn print_cancelled() {
    println!("{}", style("Installation cancelled.").yellow());
}

fn render_config() -> RenderConfig<'static> {
    if !console::colors_enabled() {
        return RenderConfig::empty()
            .with_highlighted_option_prefix(Styled::new(">"))
            .with_selected_option(Some(StyleSheet::new().with_attr(Attributes::BOLD)));
    }

    RenderConfig::default_colored()
        .with_prompt_prefix(Styled::new("?").with_fg(Color::LightCyan))
        .with_highlighted_option_prefix(Styled::new("❯").with_fg(Color::LightCyan))
        .with_selected_option(Some(
            StyleSheet::new().with_fg(Color::LightCyan).with_attr(Attributes::BOLD),
        ))
        .with_help_message(StyleSheet::new().with_fg(Color::DarkGrey))
        .with_answer(StyleSheet::new().with_fg(Color::LightCyan))
}

fn prompt<T>(result: Result<T, InquireError>) -> Result<Option<T>> {
    match result {
        Ok(value) => Ok(Some(value)),
        Err(InquireError::OperationCanceled | InquireError::OperationInterrupted) => Ok(None),
        Err(error) => Err(error).context("interactive prompt failed"),
    }
}
