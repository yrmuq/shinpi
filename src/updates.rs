use serde::Deserialize;
use std::time::Duration;

#[derive(Default)]
pub enum Status {
    #[default]
    Idle,
    Checking,
    Current,
    Available(String),
    Failed(Failure),
}

impl Status {
    pub fn can_check(&self, automatic: bool, enabled: bool) -> bool {
        !matches!(self, Self::Checking) && (!automatic || enabled)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failure {
    Request,
    Http(u16),
    Body,
    Decode,
    Channel,
    ReleaseVersion,
    InstalledVersion,
    Worker,
}

impl Failure {
    pub fn message(&self, catalog: &crate::i18n::Catalog) -> String {
        let (code, message) = match self {
            Self::Request => (
                "SHINPI-UPDATE-REQUEST",
                "Could not reach GitHub to check for updates.",
            ),
            Self::Http(status) => {
                return catalog.failure(
                    "SHINPI-UPDATE-HTTP",
                    "GitHub refused the update check with HTTP status {}.",
                    status,
                );
            }
            Self::Body => (
                "SHINPI-UPDATE-BODY",
                "Could not read the GitHub update response.",
            ),
            Self::Decode => (
                "SHINPI-UPDATE-DECODE",
                "Could not decode the GitHub release information.",
            ),
            Self::Channel => (
                "SHINPI-UPDATE-CHANNEL",
                "GitHub returned a release outside the stable channel.",
            ),
            Self::ReleaseVersion => (
                "SHINPI-UPDATE-RELEASE-VERSION",
                "GitHub returned an invalid release version.",
            ),
            Self::InstalledVersion => (
                "SHINPI-UPDATE-INSTALLED-VERSION",
                "Could not determine the installed application version.",
            ),
            Self::Worker => (
                "SHINPI-UPDATE-WORKER",
                "The background update check stopped unexpectedly.",
            ),
        };
        format!("[{code}] {}", catalog.tr(message))
    }
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    draft: bool,
    prerelease: bool,
}

fn version(value: &str) -> Option<[u64; 3]> {
    let parts = value.strip_prefix('v').unwrap_or(value).split('.');
    let parts: Vec<_> = parts
        .map(str::parse::<u64>)
        .collect::<Result<_, _>>()
        .ok()?;
    parts.try_into().ok()
}

fn installed_version(value: &str) -> Option<[u64; 3]> {
    let Some((base, build)) = value.split_once("-dev.") else {
        return version(value);
    };
    if build.is_empty() || build.starts_with('0') || !build.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    version(base)
}

fn available(release: Release, current: &str) -> Result<Option<String>, Failure> {
    if release.draft || release.prerelease {
        return Err(Failure::Channel);
    }
    let latest = version(&release.tag_name).ok_or(Failure::ReleaseVersion)?;
    let current = installed_version(current).ok_or(Failure::InstalledVersion)?;
    Ok((latest > current).then_some(release.tag_name))
}

pub fn check() -> Result<Option<String>, Failure> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(15)))
        .tls_config(
            ureq::tls::TlsConfig::builder()
                .root_certs(ureq::tls::RootCerts::PlatformVerifier)
                .build(),
        )
        .build()
        .into();
    let body = agent
        .get("https://api.github.com/repos/yrmuq/shinpi/releases/latest")
        .header("User-Agent", concat!("shinpi/", env!("CARGO_PKG_VERSION")))
        .header("Accept", "application/vnd.github+json")
        .call()
        .map_err(|error| match error {
            ureq::Error::StatusCode(status) => Failure::Http(status),
            _ => Failure::Request,
        })?
        .body_mut()
        .read_to_string()
        .map_err(|_| Failure::Body)?;
    available(
        serde_json::from_str(&body).map_err(|_| Failure::Decode)?,
        env!("CARGO_PKG_VERSION"),
    )
}

fn allowed_link(url: &str) -> bool {
    [
        "https://github.com/yrmuq/shinpi",
        "https://github.com/yrmuq/shinpi/releases/latest",
        "https://github.com/yrmuq/shinpi/blob/main/LICENSE",
    ]
    .contains(&url)
        || crate::about::parts().iter().any(|part| part.url == url)
}

pub async fn open_link(url: &str) -> Result<(), zbus::Error> {
    if !allowed_link(url) {
        return Ok(());
    }
    // Keep the client connected while the portal handles its asynchronous request.
    static CONNECTION: std::sync::OnceLock<zbus::Connection> = std::sync::OnceLock::new();
    let connection = if let Some(connection) = CONNECTION.get() {
        connection.clone()
    } else {
        let connection = zbus::Connection::session().await?;
        CONNECTION.get_or_init(|| connection).clone()
    };
    let portal = zbus::Proxy::new(
        &connection,
        "org.freedesktop.portal.Desktop",
        "/org/freedesktop/portal/desktop",
        "org.freedesktop.portal.OpenURI",
    )
    .await?;
    let options = std::collections::HashMap::<&str, zbus::Variant<'_>>::new();
    let _: zbus::OwnedObjectPath = portal.call("OpenURI", &("", url, options)).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disabled_auto_checks_still_allow_manual_checks_and_never_duplicate_requests() {
        for status in [
            Status::Idle,
            Status::Current,
            Status::Failed(Failure::Request),
            Status::Available("v1.0.0".into()),
        ] {
            assert!(!status.can_check(true, false));
            assert!(status.can_check(true, true));
            assert!(status.can_check(false, false));
            assert!(status.can_check(false, true));
        }
        for automatic in [false, true] {
            for enabled in [false, true] {
                assert!(!Status::Checking.can_check(automatic, enabled));
            }
        }
    }

    #[test]
    fn links_are_limited_to_the_application_and_readme_upstreams() {
        for part in crate::about::parts() {
            assert!(allowed_link(&part.url));
        }
        assert!(allowed_link(
            "https://github.com/yrmuq/shinpi/releases/latest"
        ));
        for url in [
            "file:///etc/passwd",
            "https://github.com/yrmuq/shinpi.evil",
            "https://example.com",
            "javascript:alert(1)",
        ] {
            assert!(!allowed_link(url));
        }
    }

    #[test]
    fn only_newer_stable_versions_are_offered() {
        for (tag, prerelease, draft, expected) in [
            ("v0.10.0", false, false, Ok(Some("v0.10.0".into()))),
            ("v0.2.0", false, false, Ok(None)),
            ("v0.1.0", false, false, Ok(None)),
            ("v0.3.0", true, false, Err(Failure::Channel)),
            ("v0.3.0", false, true, Err(Failure::Channel)),
            ("v0.3.0-beta.1", false, false, Err(Failure::ReleaseVersion)),
            ("v0.3.0-dev.1", false, false, Err(Failure::ReleaseVersion)),
            ("invalid", false, false, Err(Failure::ReleaseVersion)),
        ] {
            for current in ["0.2.0", "0.2.0-dev.1", "0.2.0-dev.12"] {
                let release = Release {
                    tag_name: tag.into(),
                    prerelease,
                    draft,
                };
                assert_eq!(available(release, current), expected, "{current} -> {tag}");
            }
        }
    }

    #[test]
    fn rejects_invalid_development_numbers() {
        for build in ["", "0", "01", "+1", "-1", "1.2", "1-dev.2", "beta"] {
            assert_eq!(installed_version(&format!("0.2.0-dev.{build}")), None);
        }
    }
}
