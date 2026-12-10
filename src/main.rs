use std::process::ExitCode;

use clap::Parser;
use ladybird_nightly_installer::cli::Cli;

fn main() -> ExitCode {
    reset_sigpipe();
    let cli = Cli::parse();

    match ladybird_nightly_installer::run(cli) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error:#}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(unix)]
fn reset_sigpipe() {
    // safety: restoring the default sigpipe handler has no preconditions.
    // without it, piping output into a command like head panics on epipe.
    unsafe {
        libc::signal(libc::SIGPIPE, libc::SIG_DFL);
    }
}

#[cfg(not(unix))]
fn reset_sigpipe() {}
