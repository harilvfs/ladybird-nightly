use std::fs::File;
use std::io::{IsTerminal, Read};
use std::path::Path;
use std::time::Duration;

use anyhow::{Context, Result, bail};
use indicatif::{ProgressBar, ProgressDrawTarget, ProgressStyle};
use ureq::Agent;

use crate::releases::Remote;

pub struct Http {
    agent: Agent,
    verbose: bool,
    progress: bool,
}

impl Http {
    pub fn new(verbose: bool, progress: bool) -> Self {
        let agent: Agent = Agent::config_builder()
            .timeout_connect(Some(Duration::from_secs(20)))
            .timeout_per_read(Some(Duration::from_secs(120)))
            .user_agent(concat!("ladybird-nightly-installer/", env!("CARGO_PKG_VERSION")))
            .build()
            .into();

        Self { agent, verbose, progress: progress && std::io::stderr().is_terminal() }
    }

    pub fn download(&self, url: &str, destination: &Path, label: &str) -> Result<u64> {
        let mut last_error = None;

        for attempt in 1..=3 {
            match self.download_once(url, destination, label) {
                Ok(bytes) => return Ok(bytes),
                Err(error) => {
                    last_error = Some(error);
                    if attempt < 3 {
                        eprintln!("download failed (attempt {attempt} of 3), retrying...");
                        std::thread::sleep(Duration::from_secs(attempt));
                    }
                }
            }
        }

        Err(last_error.expect("at least one download attempt"))
    }

    fn download_once(&self, url: &str, destination: &Path, label: &str) -> Result<u64> {
        if self.verbose {
            eprintln!("downloading {url}");
        }

        let response = self.agent.get(url).call().map_err(|error| ureq_error(url, error))?;

        let total = response
            .headers()
            .get("Content-Length")
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.parse::<u64>().ok());

        let progress = if self.progress {
            let bar = match total {
                Some(total) => ProgressBar::new(total),
                None => ProgressBar::new_spinner(),
            };
            let style = if total.is_some() {
                ProgressStyle::with_template(
                    "{msg} [{bar:36.cyan/blue}] {bytes}/{total_bytes} ({eta})",
                )
                .expect("valid progress template")
                .progress_chars("=>-")
            } else {
                ProgressStyle::with_template("{msg} {spinner} {bytes}")
                    .expect("valid spinner template")
            };
            bar.set_style(style);
            bar.set_message(label.to_string());
            bar
        } else {
            ProgressBar::with_draw_target(Some(0), ProgressDrawTarget::hidden())
        };

        if destination.exists() {
            std::fs::remove_file(destination)
                .with_context(|| format!("could not replace {}", destination.display()))?;
        }

        let mut reader = progress.wrap_read(response.into_body().into_reader());
        let mut file = File::create(destination)
            .with_context(|| format!("could not create {}", destination.display()))?;

        let result = std::io::copy(&mut reader, &mut file);
        progress.finish_and_clear();

        let bytes = result.with_context(|| format!("could not download {url}"))?;
        if bytes == 0 {
            let _ = std::fs::remove_file(destination);
            bail!("the download from {url} was empty");
        }

        Ok(bytes)
    }
}

impl Remote for Http {
    fn get_text(&self, url: &str) -> Result<String> {
        let response = self.agent.get(url).call().map_err(|error| ureq_error(url, error))?;

        let mut text = String::new();
        response
            .into_body()
            .into_reader()
            .take(8 * 1024 * 1024)
            .read_to_string(&mut text)
            .with_context(|| format!("could not read {url}"))?;
        Ok(text)
    }

    fn asset_exists(&self, url: &str) -> Result<bool> {
        match self.agent.get(url).header("Range", "bytes=0-0").call() {
            Ok(response) => Ok(matches!(response.status().as_u16(), 200 | 206)),
            Err(ureq::Error::StatusCode(403 | 404 | 410 | 416)) => Ok(false),
            Err(ureq::Error::StatusCode(code)) => {
                bail!("HTTP {code} while checking {url}")
            }
            Err(error) => Err(anyhow::anyhow!("network error while checking {url}: {error}")),
        }
    }
}

fn ureq_error(url: &str, error: ureq::Error) -> anyhow::Error {
    match error {
        ureq::Error::StatusCode(code) => anyhow::anyhow!("HTTP {code} for {url}"),
        other => anyhow::anyhow!("network error for {url}: {other}"),
    }
}
