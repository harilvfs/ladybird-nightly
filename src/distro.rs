use std::collections::HashMap;
use std::fs;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NativePackage {
    Deb,
    Dnf,
    Zypper,
    Pacman,
}

impl NativePackage {
    pub fn manager(self) -> &'static str {
        match self {
            Self::Deb => "apt-get",
            Self::Dnf => "dnf",
            Self::Zypper => "zypper",
            Self::Pacman => "pacman",
        }
    }

    pub fn extension(self) -> &'static str {
        match self {
            Self::Deb => "deb",
            Self::Dnf | Self::Zypper => "rpm",
            Self::Pacman => "pkg.tar.zst",
        }
    }

    pub fn asset_prefix(self) -> &'static str {
        match self {
            Self::Deb => "ladybird-nightly-ubuntu-26.04-x86_64",
            Self::Dnf => "ladybird-nightly-fedora-44-x86_64",
            Self::Zypper => "ladybird-nightly-opensuse-tumbleweed-x86_64",
            Self::Pacman => "ladybird-nightly-arch-x86_64",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Deb => "Ubuntu 26.04 package",
            Self::Dnf => "Fedora 44 package",
            Self::Zypper => "openSUSE Tumbleweed package",
            Self::Pacman => "Arch Linux package",
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Distro {
    pub id: String,
    pub id_like: String,
    pub version_id: Option<String>,
    pub pretty_name: Option<String>,
}

impl Distro {
    pub fn detect() -> Self {
        match fs::read_to_string("/etc/os-release") {
            Ok(contents) => Self::from_os_release(&contents),
            Err(_) => Self::default(),
        }
    }

    pub fn from_os_release(contents: &str) -> Self {
        let mut values = HashMap::new();

        for line in contents.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }

            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            values.insert(key.trim().to_string(), unquote(value.trim()));
        }

        Self {
            id: values.get("ID").cloned().unwrap_or_default(),
            id_like: values.get("ID_LIKE").cloned().unwrap_or_default(),
            version_id: values.get("VERSION_ID").cloned().filter(|v| !v.is_empty()),
            pretty_name: values.get("PRETTY_NAME").cloned().filter(|v| !v.is_empty()),
        }
    }

    pub fn display_name(&self) -> String {
        if let Some(name) = &self.pretty_name {
            return name.clone();
        }

        let mut name =
            if self.id.is_empty() { "unknown Linux".to_string() } else { self.id.clone() };
        if let Some(version) = &self.version_id {
            name.push(' ');
            name.push_str(version);
        }
        name
    }

    pub fn native_package(&self) -> Option<NativePackage> {
        if self.id == "ubuntu" && self.version_id.as_deref() == Some("26.04") {
            Some(NativePackage::Deb)
        } else if self.id == "fedora" && self.version_id.as_deref() == Some("44") {
            Some(NativePackage::Dnf)
        } else if self.id == "opensuse-tumbleweed" {
            Some(NativePackage::Zypper)
        } else if self.has_token("arch") {
            Some(NativePackage::Pacman)
        } else {
            None
        }
    }

    fn has_token(&self, token: &str) -> bool {
        self.id
            .split_whitespace()
            .chain(self.id_like.split_whitespace())
            .any(|value| value == token)
    }
}

fn unquote(value: &str) -> String {
    let value = value.trim();
    if value.len() >= 2 && value.starts_with('"') && value.ends_with('"') {
        return value[1..value.len() - 1].replace("\\\"", "\"").replace("\\\\", "\\");
    }
    value.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_ubuntu_2604() {
        let distro = Distro::from_os_release(
            "ID=ubuntu\nVERSION_ID=\"26.04\"\nPRETTY_NAME=\"Ubuntu 26.04\"\n",
        );
        assert_eq!(distro.native_package(), Some(NativePackage::Deb));
        assert_eq!(distro.display_name(), "Ubuntu 26.04");
    }

    #[test]
    fn detects_fedora_44() {
        let distro = Distro::from_os_release("ID=fedora\nVERSION_ID=44\n");
        assert_eq!(distro.native_package(), Some(NativePackage::Dnf));
    }

    #[test]
    fn detects_opensuse_tumbleweed() {
        let distro =
            Distro::from_os_release("ID=\"opensuse-tumbleweed\"\nID_LIKE=\"opensuse suse\"\n");
        assert_eq!(distro.native_package(), Some(NativePackage::Zypper));
    }

    #[test]
    fn detects_arch_derivatives_through_id_like() {
        let distro = Distro::from_os_release("ID=endeavouros\nID_LIKE=\"arch\"\n");
        assert_eq!(distro.native_package(), Some(NativePackage::Pacman));
    }

    #[test]
    fn does_not_claim_unsupported_versions() {
        let distro = Distro::from_os_release("ID=ubuntu\nVERSION_ID=24.04\n");
        assert_eq!(distro.native_package(), None);
    }

    #[test]
    fn tolerates_missing_os_release() {
        let distro = Distro::from_os_release("");
        assert_eq!(distro.native_package(), None);
        assert_eq!(distro.display_name(), "unknown Linux");
    }
}
