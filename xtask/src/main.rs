use pico_args::Arguments;
use xshell::{Shell, cmd};

const HELP: &str = r#"
Usage: cargo xtask <COMMAND>

Commands:
  ci                  Run all CI checks (fmt, clippy, check, test, taplo, deny, shell)
"#;

fn main() -> anyhow::Result<()> {
    let mut args = Arguments::from_env();
    if args.contains(["-h", "--help"]) {
        print!("{HELP}");
        return Ok(());
    }

    let sh = Shell::new()?;
    let subcommand = args.subcommand()?.unwrap_or_else(|| "ci".to_string());

    match subcommand.as_str() {
        "ci" => {
            cmd!(sh, "cargo fmt --all --check").run()?;
            cmd!(sh, "cargo clippy --workspace --all-targets --locked -- -D warnings").run()?;
            cmd!(sh, "cargo check --workspace --all-targets --locked").run()?;
            cmd!(sh, "cargo test --workspace --all-targets --locked").run()?;
            cmd!(sh, "taplo fmt --check").run()?;
            cmd!(sh, "cargo deny check").run()?;
            cmd!(sh, "shellcheck --severity=warning install.sh shellcheck.sh shfmt.sh").run()?;
            cmd!(sh, "shfmt -d -i 2 -sr install.sh shellcheck.sh shfmt.sh").run()?;

            Ok(())
        }
        _ => {
            eprintln!("Invalid command: {subcommand}");
            print!("{HELP}");
            Err(anyhow::anyhow!("Invalid command"))
        }
    }
}
