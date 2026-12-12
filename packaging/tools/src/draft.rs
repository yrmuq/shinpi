// Copyright (C) 2026 yrmuq
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::{string, Context, Result};
use serde_json::{json, Value};

pub fn needed(context: &Context) -> Result<()> {
    let repo = std::env::var("GITHUB_REPOSITORY")?;
    let sha = std::env::var("GITHUB_SHA")?;
    let target = if std::env::var("INCLUDE_FLATPAK").as_deref() == Ok("true") {
        "appimage-flatpak"
    } else {
        "appimage"
    };
    let mut built = false;
    for page in 1.. {
        let runs = context.api(&format!("repos/{repo}/actions/workflows/dev.yml/runs?head_sha={sha}&status=success&per_page=100&page={page}"), "GET", None)?;
        let runs = runs["workflow_runs"]
            .as_array()
            .ok_or("Expected workflow runs")?;
        for run in runs {
            if run["head_sha"] != sha
                || run["conclusion"] != "success"
                || !run["display_title"]
                    .as_str()
                    .is_some_and(|title| title.ends_with(&format!(" / {target}")))
            {
                continue;
            }
            let run_id = id(&run["id"])?;
            let jobs = context.api(
                &format!("repos/{repo}/actions/runs/{run_id}/jobs?per_page=100"),
                "GET",
                None,
            )?;
            built = jobs["jobs"]
                .as_array()
                .ok_or("Expected a workflow job list")?
                .iter()
                .any(|job| {
                    job["name"]
                        .as_str()
                        .and_then(|name| name.rsplit(" / ").next())
                        == Some("publish")
                        && job["conclusion"] == "success"
                });
            if built {
                break;
            }
        }
        if built || runs.len() < 100 {
            break;
        }
    }
    if let Some(path) = std::env::var_os("GITHUB_OUTPUT") {
        use std::io::Write;
        writeln!(
            std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(path)?,
            "needed={}",
            !built
        )?;
    }
    Ok(())
}

pub fn update(context: &Context) -> Result<()> {
    let repo = std::env::var("GITHUB_REPOSITORY")?;
    let commit = std::env::var("GITHUB_SHA")?;
    let current = context.api(&format!("repos/{repo}/git/ref/heads/dev"), "GET", None)?;
    if current["object"]["sha"] != commit {
        println!("Skipping a superseded development build");
        return Ok(());
    }
    let mut assets = vec!["Shinpi-x86_64.AppImage"];
    if std::env::var("INCLUDE_FLATPAK").as_deref() == Ok("true") {
        assets.push("Shinpi-x86_64.flatpak");
    }
    let dist = Context {
        root: context.root.join("dist"),
    };
    for name in &assets {
        if !dist.root.join(name).is_file() {
            return Err(format!("Missing build asset: {name}").into());
        }
    }
    let checksums = dist.run("sha256sum", &assets)?;
    let mut releases = Vec::new();
    for page in 1.. {
        let batch = context.api(
            &format!("repos/{repo}/releases?per_page=100&page={page}"),
            "GET",
            None,
        )?;
        let batch = batch.as_array().ok_or("Expected a release list")?;
        releases.extend(batch.iter().cloned());
        if batch.len() < 100 {
            break;
        }
    }
    let existing = releases.iter().find(|release| release["tag_name"] == "dev");
    if existing.is_some_and(|release| release["draft"] != true) {
        return Err("The dev release is published; refusing to change it".into());
    }
    let payload = json!({"tag_name":"dev", "target_commitish":commit, "name":"shinpi dev", "draft":true, "prerelease":false, "body":""});
    let release = if let Some(existing) = existing {
        context.api(
            &format!("repos/{repo}/releases/{}", id(&existing["id"])?),
            "PATCH",
            Some(&payload),
        )?
    } else {
        context.api(&format!("repos/{repo}/releases"), "POST", Some(&payload))?
    };
    let asset_list = format!("repos/{repo}/releases/{}/assets", id(&release["id"])?);
    let previous = context.api(&asset_list, "GET", None)?;
    // GitHub treats case-only filename changes as duplicates.
    for asset in previous.as_array().ok_or("Expected a release asset list")? {
        let name = string(&asset["name"])?;
        if !assets.contains(&name) {
            context.api(
                &format!("repos/{repo}/releases/assets/{}", id(&asset["id"])?),
                "DELETE",
                None,
            )?;
        }
    }
    let mut args = vec!["release", "upload", "dev"];
    args.extend(assets.iter().copied());
    args.extend(["--repo", &repo, "--clobber"]);
    dist.run("gh", &args)?;
    let uploaded = context.api(&asset_list, "GET", None)?;
    let uploaded = uploaded.as_array().ok_or("Expected a release asset list")?;
    if uploaded.len() != assets.len() {
        return Err("Unexpected assets on the dev draft".into());
    }
    crate::checks::github_digests(uploaded, &checksums)?;
    println!("{}", string(&release["html_url"])?);
    Ok(())
}

fn id(value: &Value) -> Result<u64> {
    value
        .as_u64()
        .ok_or_else(|| "Expected a release or asset ID".into())
}
