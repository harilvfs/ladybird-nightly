use std::collections::HashSet;
use std::sync::OnceLock;

use anyhow::{Context, Result, bail};
use regex::Regex;
use serde::{Deserialize, Serialize};

use crate::distro::NativePackage;

pub const APPIMAGE_PREFIX: &str = "ladybird-nightly-appimage-x86_64";
pub const FLATPAK_PREFIX: &str = "ladybird-nightly-flatpak-x86_64";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum InstallMethod {
    #[serde(rename = "deb")]
    Deb,
    #[serde(rename = "dnf")]
    Dnf,
    #[serde(rename = "zypper")]
    Zypper,
    #[serde(rename = "pacman")]
    Pacman,
    #[serde(rename = "appimage")]
    AppImage,
    #[serde(rename = "flatpak")]
    Flatpak,
}

impl InstallMethod {
    pub fn from_package(package: NativePackage) -> Self {
        match package {
            NativePackage::Deb => Self::Deb,
            NativePackage::Dnf => Self::Dnf,
            NativePackage::Zypper => Self::Zypper,
            NativePackage::Pacman => Self::Pacman,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Deb => "Ubuntu 26.04 package",
            Self::Dnf => "Fedora 44 package",
            Self::Zypper => "openSUSE Tumbleweed package",
            Self::Pacman => "Arch Linux package",
            Self::AppImage => "AppImage",
            Self::Flatpak => "Flatpak",
        }
    }

    pub fn package_name(self) -> Option<&'static str> {
        match self {
            Self::Deb | Self::Dnf | Self::Zypper => Some("ladybird"),
            Self::Pacman => Some("ladybird-nightly"),
            Self::AppImage | Self::Flatpak => None,
        }
    }

    pub fn needs_root(self) -> bool {
        matches!(self, Self::Deb | Self::Dnf | Self::Zypper | Self::Pacman)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    pub method: InstallMethod,
    pub prefix: String,
    pub extension: String,
}

impl Target {
    pub fn native(package: NativePackage) -> Self {
        Self {
            method: InstallMethod::from_package(package),
            prefix: package.asset_prefix().to_string(),
            extension: package.extension().to_string(),
        }
    }

    pub fn appimage() -> Self {
        Self {
            method: InstallMethod::AppImage,
            prefix: APPIMAGE_PREFIX.to_string(),
            extension: "AppImage".to_string(),
        }
    }

    pub fn flatpak() -> Self {
        Self {
            method: InstallMethod::Flatpak,
            prefix: FLATPAK_PREFIX.to_string(),
            extension: "flatpak".to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TagInfo {
    pub tag: String,
    pub date: String,
    pub sha: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resolved {
    pub method: InstallMethod,
    pub tag: TagInfo,
    pub asset_name: String,
    pub url: String,
}

pub trait Remote {
    fn get_text(&self, url: &str) -> Result<String>;
    fn asset_exists(&self, url: &str) -> Result<bool>;
}

pub struct Resolver<'a> {
    remote: &'a dyn Remote,
    repo: &'a str,
}

impl<'a> Resolver<'a> {
    pub fn new(remote: &'a dyn Remote, repo: &'a str) -> Self {
        Self { remote, repo }
    }

    pub fn resolve(&self, targets: &[Target], verbose: bool) -> Result<Resolved> {
        if targets.is_empty() {
            bail!("no install method is available on this system");
        }

        let feed_url = feed_url(self.repo);
        if verbose {
            eprintln!("reading release feed: {feed_url}");
        }

        let feed = self
            .remote
            .get_text(&feed_url)
            .with_context(|| format!("could not read {feed_url}"))?;
        let tags = parse_tags(&feed)?;

        if tags.is_empty() {
            bail!("no packages-* releases were found in the release feed");
        }

        if verbose {
            eprintln!("found {} package release(s), newest: {}", tags.len(), tags[0].tag);
        }

        for target in targets {
            for tag in &tags {
                for asset_name in asset_names(target, tag) {
                    let url = asset_url(self.repo, &tag.tag, &asset_name);
                    if verbose {
                        eprintln!("checking {url}");
                    }

                    if self.remote.asset_exists(&url)? {
                        return Ok(Resolved {
                            method: target.method,
                            tag: tag.clone(),
                            asset_name,
                            url,
                        });
                    }
                }
            }
        }

        let wanted =
            targets.iter().map(|target| target.method.label()).collect::<Vec<_>>().join(", ");
        bail!("no nightly asset was found for: {wanted}");
    }
}

pub fn feed_url(repo: &str) -> String {
    format!("https://github.com/{repo}/releases.atom")
}

pub fn asset_url(repo: &str, tag: &str, asset_name: &str) -> String {
    format!("https://github.com/{repo}/releases/download/{tag}/{asset_name}")
}

pub fn asset_names(target: &Target, tag: &TagInfo) -> Vec<String> {
    vec![
        format!("{}-{}-{}.{}", target.prefix, tag.date, tag.sha, target.extension),
        // fixed-name aliases are kept as a fallback for the site links.
        format!("{}.{}", target.prefix, target.extension),
    ]
}

pub fn parse_tags(feed: &str) -> Result<Vec<TagInfo>> {
    let mut seen = HashSet::new();
    let mut tags = Vec::new();

    for found in package_tag_regex().find_iter(feed) {
        let tag = found.as_str();
        if seen.insert(tag.to_string())
            && let Some(info) = parse_tag(tag)
        {
            tags.push(info);
        }
    }

    tags.sort_by(|left, right| right.date.cmp(&left.date));

    Ok(tags)
}

fn parse_tag(value: &str) -> Option<TagInfo> {
    let captures = package_tag_regex().captures(value)?;
    Some(TagInfo {
        tag: value.to_string(),
        date: captures.get(1)?.as_str().to_string(),
        sha: captures.get(2)?.as_str().to_string(),
    })
}

fn package_tag_regex() -> &'static Regex {
    static REGEX: OnceLock<Regex> = OnceLock::new();
    REGEX.get_or_init(|| {
        Regex::new(r"packages-(\d{8})-([0-9a-f]{7,40})").expect("valid package tag regex")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    struct FakeRemote {
        feed: String,
        existing: HashSet<String>,
    }

    impl Remote for FakeRemote {
        fn get_text(&self, _url: &str) -> Result<String> {
            Ok(self.feed.clone())
        }

        fn asset_exists(&self, url: &str) -> Result<bool> {
            Ok(self.existing.contains(url))
        }
    }

    fn feed(entries: &[(&str, &str)]) -> String {
        let mut body = String::from(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<feed xmlns="http://www.w3.org/2005/Atom">
  <title>Release notes from ladybird-nightly</title>
  <id>tag:github.com,2008:/harilvfs/ladybird-nightly/releases</id>
  <updated>2026-12-08T00:00:00Z</updated>
"#,
        );
        for (updated, tag) in entries {
            body.push_str(&format!(
                r#"  <entry>
    <id>tag:github.com,2008:Repository/1/{tag}</id>
    <updated>{updated}</updated>
    <link rel="alternate" type="text/html" href="https://github.com/harilvfs/ladybird-nightly/releases/tag/{tag}"/>
    <title>{tag}</title>
  </entry>
"#
            ));
        }
        body.push_str("</feed>\n");
        body
    }

    #[test]
    fn parses_package_tags_and_ignores_other_releases() {
        let feed = feed(&[
            ("2026-12-07T23:00:00Z", "packages-20261207-abcdef1"),
            ("2026-12-06T23:00:00Z", "installer-v0.1.0"),
            ("2026-12-05T23:00:00Z", "packages-20261205-123abcd"),
        ]);
        let tags = parse_tags(&feed).unwrap();
        assert_eq!(tags.len(), 2);
        assert_eq!(tags[0].tag, "packages-20261207-abcdef1");
        assert_eq!(tags[0].date, "20261207");
        assert_eq!(tags[0].sha, "abcdef1");
    }

    #[test]
    fn keeps_newest_first_and_dedupes() {
        let feed = feed(&[
            ("2026-12-05T23:00:00Z", "packages-20261205-123abcd"),
            ("2026-12-07T23:00:00Z", "packages-20261207-abcdef1"),
            ("2026-12-07T23:00:00Z", "packages-20261207-abcdef1"),
        ]);
        let tags = parse_tags(&feed).unwrap();
        assert_eq!(tags.len(), 2);
        assert_eq!(tags[0].date, "20261207");
        assert_eq!(tags[1].date, "20261205");
    }

    #[test]
    fn builds_versioned_and_fixed_asset_names() {
        let target = Target::native(NativePackage::Pacman);
        let tag = TagInfo {
            tag: "packages-20261207-abcdef1".to_string(),
            date: "20261207".to_string(),
            sha: "abcdef1".to_string(),
        };
        assert_eq!(
            asset_names(&target, &tag),
            vec![
                "ladybird-nightly-arch-x86_64-20261207-abcdef1.pkg.tar.zst".to_string(),
                "ladybird-nightly-arch-x86_64.pkg.tar.zst".to_string(),
            ]
        );
    }

    #[test]
    fn resolver_prefers_native_then_falls_back() {
        let tag = "packages-20261207-abcdef1";
        let native_url = asset_url(
            "harilvfs/ladybird-nightly",
            tag,
            "ladybird-nightly-arch-x86_64-20261207-abcdef1.pkg.tar.zst",
        );
        let appimage_url = asset_url(
            "harilvfs/ladybird-nightly",
            tag,
            "ladybird-nightly-appimage-x86_64-20261207-abcdef1.AppImage",
        );
        let remote = FakeRemote {
            feed: feed(&[("2026-12-07T23:00:00Z", tag)]),
            existing: HashSet::from([appimage_url.clone()]),
        };
        let resolver = Resolver::new(&remote, "harilvfs/ladybird-nightly");
        let resolved = resolver
            .resolve(&[Target::native(NativePackage::Pacman), Target::appimage()], false)
            .unwrap();
        assert_eq!(resolved.method, InstallMethod::AppImage);
        assert_eq!(resolved.url, appimage_url);
        assert_ne!(resolved.url, native_url);
    }

    #[test]
    fn resolver_uses_older_tag_if_newest_lacks_the_asset() {
        let newest = "packages-20261207-abcdef1";
        let older = "packages-20261206-123abcd";
        let older_url = asset_url(
            "harilvfs/ladybird-nightly",
            older,
            "ladybird-nightly-flatpak-x86_64-20261206-123abcd.flatpak",
        );
        let remote = FakeRemote {
            feed: feed(&[("2026-12-07T23:00:00Z", newest), ("2026-12-06T23:00:00Z", older)]),
            existing: HashSet::from([older_url.clone()]),
        };
        let resolver = Resolver::new(&remote, "harilvfs/ladybird-nightly");
        let resolved = resolver.resolve(&[Target::flatpak()], false).unwrap();
        assert_eq!(resolved.tag.tag, older);
        assert_eq!(resolved.url, older_url);
    }

    #[test]
    fn resolver_errors_when_nothing_matches() {
        let remote = FakeRemote {
            feed: feed(&[("2026-12-07T23:00:00Z", "packages-20261207-abcdef1")]),
            existing: HashSet::new(),
        };
        let resolver = Resolver::new(&remote, "harilvfs/ladybird-nightly");
        assert!(resolver.resolve(&[Target::appimage()], false).is_err());
    }
}
