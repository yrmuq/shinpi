// Copyright (C) 2026 yrmuq
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::{string, Context, Result};
use semver::{Version, VersionReq};
use serde_json::Value;
use std::collections::BTreeMap;

type Packages = BTreeMap<String, Vec<Version>>;

fn packages(lockfile: &str) -> Result<Packages> {
    let lock: toml::Value = toml::from_str(lockfile)?;
    let mut result = Packages::new();
    for entry in lock["package"].as_array().ok_or("Missing Cargo packages")? {
        let name = entry["name"].as_str().ok_or("Missing package name")?;
        let version = entry["version"].as_str().ok_or("Missing package version")?;
        result
            .entry(name.to_owned())
            .or_default()
            .push(Version::parse(version)?);
    }
    for versions in result.values_mut() {
        versions.sort_unstable();
    }
    Ok(result)
}

fn versions<'a>(packages: &'a Packages, name: &str) -> &'a [Version] {
    packages.get(name).map(Vec::as_slice).unwrap_or_default()
}

fn covers(main: &Packages, proposed: &Packages, deps: &Packages, alerts: &[Value]) -> Result<bool> {
    let mut verified = false;
    for alert in alerts {
        let dependency = &alert["dependency"];
        let package = &dependency["package"];
        if !matches!(package["ecosystem"].as_str(), Some("rust" | "cargo"))
            || !matches!(
                dependency["manifest_path"].as_str(),
                Some("Cargo.lock" | "Cargo.toml" | "packaging/tools/Cargo.toml")
            )
        {
            continue;
        }
        let name = string(&package["name"])?;
        let before = versions(main, name);
        let after = versions(proposed, name);
        if before == after {
            continue;
        }
        let vulnerable = VersionReq::parse(string(
            &alert["security_vulnerability"]["vulnerable_version_range"],
        )?)?;
        if !before.iter().any(|version| vulnerable.matches(version)) {
            continue;
        }
        let accepted = versions(deps, name);
        if after
            .iter()
            .chain(accepted)
            .any(|version| !version.pre.is_empty() || vulnerable.matches(version))
        {
            return Ok(false);
        }
        verified = true;
    }
    Ok(verified)
}

pub fn check(context: &Context, source: &str, alerts: &str) -> Result<()> {
    let main = packages(&context.git(&["show", "origin/main:Cargo.lock"])?)?;
    let proposed = packages(&context.git(&["show", &format!("{source}:Cargo.lock")])?)?;
    let deps = packages(&context.git(&["show", "origin/deps:Cargo.lock"])?)?;
    let alerts = serde_json::from_str::<Vec<Value>>(alerts)?;
    if covers(&main, &proposed, &deps, &alerts)? {
        return Ok(());
    }
    Err("Could not verify coverage of the proposed Cargo fixes".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn coverage_checks_all_affected_lockfile_versions() {
        let packages = |versions: &[&str]| {
            Packages::from([(
                "example".into(),
                versions
                    .iter()
                    .map(|version| Version::parse(version).unwrap())
                    .collect(),
            )])
        };
        let alerts = vec![
            json!({
                "dependency": {
                    "package": {"ecosystem": "rust", "name": "example"},
                    "manifest_path": "Cargo.lock",
                },
                "security_vulnerability": {"vulnerable_version_range": ">=1.0, <1.2"},
            }),
            json!({
                "dependency": {
                    "package": {"ecosystem": "rust", "name": "example"},
                    "manifest_path": "Cargo.lock",
                },
                "security_vulnerability": {"vulnerable_version_range": ">=2.0, <2.3"},
            }),
        ];
        let before = packages(&["1.0.0", "2.0.0"]);
        let proposed = packages(&["1.2.0", "2.3.0"]);
        let newer = packages(&["1.9.0", "2.5.0"]);
        assert!(covers(&before, &proposed, &newer, &alerts).unwrap());
        let remaining = packages(&["1.9.0", "2.1.0"]);
        assert!(!covers(&before, &proposed, &remaining, &alerts).unwrap());
    }
}
