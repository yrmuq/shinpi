// Copyright (C) 2026 yrmuq
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::{notes, Context, Result};
use regex::Regex;
use std::fs::{self, OpenOptions};
use std::io::Write;

pub fn parse_version(value: &str) -> Result<[u64; 3]> {
    if !Regex::new(r"^[0-9]+\.[0-9]+\.[0-9]+$")
        .unwrap()
        .is_match(value)
    {
        return Err("Package version must be X.Y.Z".into());
    }
    let parts = value
        .split('.')
        .map(str::parse)
        .collect::<std::result::Result<Vec<_>, _>>()?;
    Ok(parts
        .try_into()
        .map_err(|_| "Package version must be X.Y.Z")?)
}

pub fn version(context: &Context) -> Result<[u64; 3]> {
    let manifest: toml::Value =
        toml::from_str(&fs::read_to_string(context.root.join("Cargo.toml"))?)?;
    parse_version(
        manifest["package"]["version"]
            .as_str()
            .ok_or("Missing package version")?,
    )
}

pub fn bump(context: &Context, value: &str) -> Result<()> {
    parse_version(value)?;
    let cargo = context.root.join("Cargo.toml");
    let lock = context.root.join("Cargo.lock");
    let manifest = fs::read_to_string(&cargo)?;
    let lockfile = fs::read_to_string(&lock)?;
    let pattern = Regex::new(r#"(?m)^(version = ")[^"\n]+(")"#)?;
    let locked = Regex::new(r#"(\[\[package\]\]\nname = "shinpi"\nversion = ")[^"\n]+(")"#)?;
    if !pattern.is_match(&manifest) || locked.captures_iter(&lockfile).count() != 1 {
        return Err("Expected one shinpi package in Cargo.toml and Cargo.lock".into());
    }
    let replacement = format!("${{1}}{value}${{2}}");
    let cargo_new = pattern.replacen(&manifest, 1, replacement.as_str());
    let lock_new = locked.replace(&lockfile, replacement.as_str());
    fs::write(cargo, cargo_new.as_bytes())?;
    fs::write(lock, lock_new.as_bytes())?;
    fs::write(context.root.join("VERSION"), format!("{value}\n"))?;
    Ok(())
}

fn output(values: &[(&str, &str)]) -> Result<()> {
    if let Some(path) = std::env::var_os("GITHUB_OUTPUT") {
        let mut file = OpenOptions::new().create(true).append(true).open(path)?;
        for (key, value) in values {
            writeln!(file, "{key}={value}")?;
        }
    }
    Ok(())
}

fn ancestor(context: &Context, first: &str, second: &str) -> Result<bool> {
    context.succeeds("git", &["merge-base", "--is-ancestor", first, second])
}

const MAIN: &str = "refs/remotes/origin/main";
const VERSION_FILES: &[&str] = &["Cargo.toml", "Cargo.lock", "VERSION"];

fn configure_identity(context: &Context) -> Result<()> {
    context.git(&["config", "user.name", "github-actions[bot]"])?;
    context.git(&[
        "config",
        "user.email",
        "41898282+github-actions[bot]@users.noreply.github.com",
    ])?;
    Ok(())
}

fn is_sha(value: &str) -> bool {
    value.len() == 40
        && value
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

fn program_changes(context: &Context, before: &str, after: &str) -> Result<bool> {
    Ok(context
        .run(
            "sh",
            &["packaging/release/program-changes.sh", before, after],
        )?
        .trim()
        .parse()?)
}

fn release_records(context: &Context) -> Result<Vec<(String, bool, bool)>> {
    let repo = std::env::var("GITHUB_REPOSITORY")?;
    let records = context.run(
        "gh",
        &[
            "api",
            "--paginate",
            "--jq",
            ".[] | [.tag_name, .draft, .prerelease] | @tsv",
            &format!("repos/{repo}/releases?per_page=100"),
        ],
    )?;
    records
        .lines()
        .map(|line| {
            let mut fields = line.split('\t');
            let tag = fields.next().ok_or("Missing release tag")?.to_owned();
            let draft = fields
                .next()
                .ok_or("Missing release draft status")?
                .parse()?;
            let prerelease = fields.next().ok_or("Missing release channel")?.parse()?;
            Ok((tag, draft, prerelease))
        })
        .collect()
}

fn stable_tag(context: &Context, records: &[(String, bool, bool)]) -> Result<Option<String>> {
    if !records
        .iter()
        .any(|(_, draft, prerelease)| !draft && !prerelease)
    {
        return Ok(None);
    }
    let repo = std::env::var("GITHUB_REPOSITORY")?;
    let tag = context.run(
        "gh",
        &[
            "api",
            &format!("repos/{repo}/releases/latest"),
            "--jq",
            ".tag_name",
        ],
    )?;
    let tag = tag.trim();
    parse_version(
        tag.strip_prefix('v')
            .ok_or("Unexpected latest stable tag")?,
    )?;
    Ok(Some(tag.to_owned()))
}

fn weekly_cutoff() -> Result<String> {
    let cutoff = std::env::var("RELEASE_CUTOFF")?;
    if !Regex::new(r"^\d{4}-\d{2}-\d{2}$")?.is_match(&cutoff) {
        return Err("Invalid Friday release cutoff".into());
    }
    Ok(cutoff)
}

fn fetch_release_refs(context: &Context) -> Result<()> {
    context.git(&[
        "fetch",
        "--tags",
        "origin",
        "refs/heads/main:refs/remotes/origin/main",
    ])?;
    Ok(())
}

fn reservation_prefix(mode: &str, source: &str) -> Result<String> {
    match mode {
        "feature" => Ok(format!("release-source/{source}")),
        "weekly" => Ok(format!("release-week/{}", weekly_cutoff()?)),
        _ => Err("Unknown stable release mode".into()),
    }
}

fn release_outputs(version: &str, commit: &str) -> Result<()> {
    output(&[("ready", "true"), ("version", version), ("commit", commit)])
}

pub fn prepare(context: &Context, mode: &str, source: &str, before: &str) -> Result<()> {
    if !is_sha(source) {
        return Err("Expected the exact release source SHA".into());
    }
    fetch_release_refs(context)?;
    configure_identity(context)?;
    if !ancestor(context, source, MAIN)? {
        return Err("Release source is outside the main branch".into());
    }
    let prefix = reservation_prefix(mode, source)?;
    let completed = format!("release-complete/{prefix}");
    if !context.git(&["tag", "--list", &completed])?.is_empty() {
        return output(&[("ready", "false")]);
    }

    let reservations = context.git(&["tag", "--list", &format!("{prefix}/v*")])?;
    if let Some(reserved) = reservations.lines().next() {
        if reservations.lines().count() != 1 {
            return Err("Multiple versions reserved for the same stable release".into());
        }
        let value = reserved.rsplit("/v").next().ok_or("Invalid reservation")?;
        let commit = context.git(&["rev-parse", &format!("{reserved}^{{commit}}")])?;
        context.git(&["checkout", "--detach", &commit])?;
        if version(context)? != parse_version(value)? {
            return Err("Reserved source has an inconsistent version".into());
        }
        fs::write(
            context.root.join("notes.md"),
            context.git(&[
                "for-each-ref",
                "--format=%(contents)",
                &format!("refs/tags/{reserved}"),
            ])?,
        )?;
        return release_outputs(value, &commit);
    }

    context.git(&["checkout", "--detach", source])?;
    if mode == "feature" {
        let parents = context.git(&["rev-list", "--parents", "-n", "1", "HEAD"])?;
        if parents.split_whitespace().count() != 3
            || context.git(&["log", "-1", "--format=%s"])? != "Merge branch 'dev'"
        {
            return output(&[("ready", "false")]);
        }
    }

    let records = release_records(context)?;
    let stable = stable_tag(context, &records)?;
    let empty_tree = context.git(&["mktree"])?;
    let base = stable.as_deref().unwrap_or(
        if before.is_empty() || before.bytes().all(|byte| byte == b'0') {
            &empty_tree
        } else {
            before
        },
    );
    if !program_changes(context, base, source)? {
        return output(&[("ready", "false")]);
    }
    let [major, minor, mut patch] = version(context)?;
    if let Some(tag) = &stable {
        let latest = parse_version(tag.trim_start_matches('v'))?;
        if mode == "weekly" {
            let tagged = context.git(&["rev-list", "--parents", "-n", "1", tag])?;
            let mut commits = tagged.split_whitespace();
            let tagged_commit = commits.next().ok_or("Missing latest stable commit")?;
            let released_source = commits.next().unwrap_or(tagged_commit);
            if [latest[0], latest[1]] > [major, minor]
                || !ancestor(context, released_source, source)?
            {
                return output(&[("ready", "false")]);
            }
        }
    }
    let value = if mode == "weekly" {
        let tags = context.git(&["tag", "--list"])?;
        for tag in tags
            .lines()
            .chain(records.iter().map(|(tag, _, _)| tag.as_str()))
        {
            let name = tag.rsplit('/').next().unwrap_or("");
            if let Some(version) = name.strip_prefix('v') {
                if let Ok([series_major, series_minor, allocated]) = parse_version(version) {
                    if [series_major, series_minor] == [major, minor] {
                        patch = patch.max(allocated);
                    }
                }
            }
        }
        format!(
            "{major}.{minor}.{}",
            patch.checked_add(1).ok_or("Version overflow")?
        )
    } else {
        format!(
            "{major}.{}.0",
            minor.checked_add(1).ok_or("Version overflow")?
        )
    };
    let tag = format!("v{value}");
    if records.iter().any(|(name, _, _)| name == &tag)
        || !context.git(&["tag", "--list", &tag])?.is_empty()
    {
        return Err(format!("Stable version {tag} has already been allocated").into());
    }
    let notes = if mode == "weekly" {
        let diff = context.git(&["diff", base, source])?;
        let body = notes::deps(&diff);
        if body.is_empty() {
            "Updated dependencies and platform requirements.\n".into()
        } else {
            body
        }
    } else {
        "Stable feature release.\n".into()
    };
    fs::write(context.root.join("notes.md"), &notes)?;
    bump(context, &value)?;
    let mut add = vec!["add"];
    add.extend(VERSION_FILES);
    context.git(&add)?;
    context.git(&["commit", "-m", &format!("Version {value}")])?;
    let commit = context.git(&["rev-parse", "HEAD"])?;
    let reservation = format!("{prefix}/{tag}");
    context.git(&["tag", "-a", &reservation, "-F", "notes.md"])?;
    context.git(&["push", "origin", &format!("refs/tags/{reservation}")])?;
    release_outputs(&value, &commit)
}

const STABLE_PACKAGES: &[&str] = &[
    "Shinpi-x86_64.AppImage",
    "Shinpi-x86_64.AppImage.zsync",
    "Shinpi-x86_64.flatpak",
    "Shinpi.flatpakref",
];
const MANIFEST: &str = "SHA256SUMS";

pub fn checksums(context: &Context, verify: bool) -> Result<()> {
    let dist = Context {
        root: context.root.join("dist"),
    };
    let expected = dist.run("sha256sum", STABLE_PACKAGES)?;
    let manifest = dist.root.join(MANIFEST);
    if verify {
        if fs::read_to_string(manifest)? != expected {
            return Err("SHA256SUMS does not match the stable packages".into());
        }
    } else {
        fs::write(manifest, expected)?;
    }
    Ok(())
}

fn push_main_version(context: &Context) -> Result<bool> {
    let push = ["push", "origin", "HEAD:refs/heads/main"];
    if let Some(token) = std::env::var_os("RELEASE_PUSH_TOKEN").filter(|value| !value.is_empty()) {
        let mut command = context.command(
            "git",
            &[
                "-c",
                "http.https://github.com/.extraheader=",
                "-c",
                "credential.helper=",
                "-c",
                "credential.helper=!gh auth git-credential",
            ],
        );
        let status = command.args(push).env("GH_TOKEN", token).status()?;
        return Ok(status.success());
    }
    context.succeeds("git", &push)
}

fn update_main_version(context: &Context, commit: &str, value: &str) -> Result<()> {
    let source = context.git(&["rev-parse", &format!("{commit}^")])?;
    let requested = parse_version(value)?;
    for attempt in 0..=1 {
        fetch_release_refs(context)?;
        if !ancestor(context, &source, MAIN)? {
            return Err("Published source no longer belongs to main".into());
        }
        context.git(&["checkout", "--detach", MAIN])?;
        if version(context)? >= requested {
            return Ok(());
        }
        if context.git(&["rev-parse", "HEAD"])? == source {
            context.git(&["merge", "--ff-only", commit])?;
        } else {
            // Keep commits that landed after the cutoff out of the published tag.
            bump(context, value)?;
            let mut add = vec!["add"];
            add.extend(VERSION_FILES);
            context.git(&add)?;
            context.git(&["commit", "-m", &format!("Version {value}")])?;
        }
        if push_main_version(context)? {
            return Ok(());
        }
        if attempt == 1 {
            return Err(
                "The release version could not be pushed to main after a fresh fetch".into(),
            );
        }
    }
    unreachable!()
}

pub fn publish(
    context: &Context,
    mode: &str,
    value: &str,
    source: &str,
    commit: &str,
) -> Result<()> {
    configure_identity(context)?;
    fetch_release_refs(context)?;
    let requested = parse_version(value)?;
    let tag = format!("v{value}");
    let prefix = reservation_prefix(mode, source)?;
    let reservation = format!("refs/tags/{prefix}/{tag}");
    if !is_sha(commit)
        || context.git(&["rev-parse", &format!("{reservation}^{{commit}}")])? != commit
    {
        return Err("Built source does not match the reserved stable release".into());
    }
    context.git(&["checkout", "--detach", commit])?;
    if version(context)? != requested {
        return Err("Built package version differs from the release".into());
    }
    checksums(context, true)?;
    let records = release_records(context)?;
    let existing = records.iter().find(|(name, _, _)| name == &tag);
    if existing.is_some_and(|(_, _, prerelease)| *prerelease) {
        return Err("Reserved stable version already exists as a prerelease".into());
    }
    if existing.is_none_or(|(_, draft, _)| *draft) {
        if let Some(latest) = stable_tag(context, &records)? {
            if parse_version(latest.trim_start_matches('v'))? >= requested {
                return Err("A newer stable version was published before this release".into());
            }
        }
        let tag_ref = format!("refs/tags/{tag}");
        if context.git(&["tag", "--list", &tag])?.is_empty() {
            context.git(&["tag", &tag, commit])?;
            context.git(&["push", "origin", &tag_ref])?;
        } else if context.git(&["rev-parse", &format!("{tag_ref}^{{commit}}")])? != commit {
            return Err("Release tag differs from the built source".into());
        }
        let repo = std::env::var("GITHUB_REPOSITORY")?;
        let title = format!("shinpi {value}");
        let notes = context.git(&["for-each-ref", "--format=%(contents)", &reservation])?;
        fs::write(context.root.join("notes.md"), notes)?;
        if existing.is_none() {
            context.run(
                "gh",
                &[
                    "release",
                    "create",
                    &tag,
                    "--repo",
                    &repo,
                    "--verify-tag",
                    "--draft",
                    "--title",
                    &title,
                    "--notes-file",
                    "notes.md",
                ],
            )?;
        }
        let mut names = STABLE_PACKAGES.to_vec();
        names.push(MANIFEST);
        let mut upload = vec!["release", "upload", &tag];
        upload.extend(names.iter().copied());
        upload.extend(["--repo", &repo, "--clobber"]);
        let dist = Context {
            root: context.root.join("dist"),
        };
        let expected = dist.run("sha256sum", &names)?;
        dist.run("gh", &upload)?;
        let url = context.run(
            "gh",
            &[
                "release", "view", &tag, "--repo", &repo, "--json", "apiUrl", "--jq", ".apiUrl",
            ],
        )?;
        let path = url
            .trim()
            .strip_prefix(&format!("https://api.github.com/repos/{repo}/releases/"))
            .ok_or("Unexpected release API URL")?;
        let id = path.parse::<u64>()?;
        let assets = context.api(&format!("repos/{repo}/releases/{id}/assets"), "GET", None)?;
        let assets = assets.as_array().ok_or("Expected a release asset list")?;
        if assets.len() != names.len() {
            return Err("Unexpected assets on the stable release draft".into());
        }
        crate::checks::github_digests(assets, &expected)?;
        context.run(
            "gh",
            &[
                "release",
                "edit",
                &tag,
                "--repo",
                &repo,
                "--draft=false",
                "--latest",
            ],
        )?;
    }
    update_main_version(context, commit, value)?;
    let completed = format!("release-complete/{prefix}");
    if context.git(&["tag", "--list", &completed])?.is_empty() {
        context.git(&["tag", &completed, commit])?;
        context.git(&["push", "origin", &format!("refs/tags/{completed}")])?;
    }
    Ok(())
}
