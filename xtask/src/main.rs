use pico_args::Arguments;
use xshell::{Shell, cmd};

const HELP: &str = r#"
Usage: cargo xtask <COMMAND>

Commands:
  ci                  Run all CI checks (fmt, clippy, test, etc.)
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
            cmd!(sh, "cargo clippy --workspace -- -D warnings").run()?;
            cmd!(sh, "cargo test --workspace --locked").run()?;
            if cmd!(sh, "taplo --version").run().is_ok() {
                cmd!(sh, "taplo fmt --check").run()?;
            } else {
                println!("Warning: taplo not found, skipping.");
            }
            if cmd!(sh, "cargo deny --version").run().is_ok() {
                cmd!(sh, "cargo deny check").run()?;
            } else {
                println!("Warning: cargo-deny not found, skipping.");
            }

            Ok(())
        }
        _ => {
            eprintln!("Invalid command: {subcommand}");
            print!("{HELP}");
            Err(anyhow::anyhow!("Invalid command"))
        }
    }
}
