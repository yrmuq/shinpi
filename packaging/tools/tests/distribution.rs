// Copyright (C) 2026 yrmuq
// SPDX-License-Identifier: GPL-3.0-or-later

use serde_json::{json, Value};
use shinpi_tools::{flow, Context};
use std::fs;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::OnceLock;

static NEXT: AtomicU64 = AtomicU64::new(0);
static STUBS: OnceLock<PathBuf> = OnceLock::new();

fn stubs() -> &'static PathBuf {
    STUBS.get_or_init(|| {
        let path = std::env::temp_dir().join(format!("shinpi-stubs-{}", std::process::id()));
        fs::create_dir(&path).unwrap();
        for (name, source) in [("gh", GH), ("curl", CURL)] {
            fs::write(path.join(name), source).unwrap();
            fs::set_permissions(path.join(name), fs::Permissions::from_mode(0o755)).unwrap();
        }
        path
    })
}

struct Fixture {
    root: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        // Publish executable stubs once before any parallel test can fork.
        stubs();
        let root = std::env::temp_dir().join(format!(
            "shinpi-tools-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&root).unwrap();
        let fixture = Self { root };
        fixture.write(
            "ref.json",
            &json!({"object":{"sha":"a".repeat(40)}}).to_string(),
        );
        fixture.write("releases.json", "[]");
        fixture.write("assets.json", "[]");
        fixture.write("runs.json", r#"{"workflow_runs":[]}"#);
        fixture.write(
            "jobs.json",
            r#"{"jobs":[{"name":"publish","conclusion":"success"}]}"#,
        );
        fixture.write(
            "release.json",
            r#"{"id":7,"html_url":"https://github.com/owner/repo/releases/7"}"#,
        );
        fixture
    }

    fn write(&self, path: &str, text: &str) {
        let path = self.root.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn read(&self, path: &str) -> String {
        fs::read_to_string(self.root.join(path)).unwrap()
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_shinpi-tools"));
        command
            .current_dir(&self.root)
            .args(args)
            .env(
                "PATH",
                format!("{}:{}", stubs().display(), std::env::var("PATH").unwrap()),
            )
            .env("STUB_DIR", &self.root)
            .env("GITHUB_REPOSITORY", "owner/repo")
            .env("GITHUB_SHA", "a".repeat(40))
            .env("GITHUB_OUTPUT", self.root.join("output"))
            .env("RELEASE_CUTOFF", "2026-12-11")
            .env("INCLUDE_FLATPAK", "false");
        command
    }

    fn run(&self, args: &[&str]) -> Output {
        let output = self.command(args).output().unwrap();
        assert!(
            output.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        output
    }

    fn fails(&self, args: &[&str], message: &str) {
        let output = self.command(args).output().unwrap();
        assert!(!output.status.success(), "{args:?}");
        assert!(
            String::from_utf8_lossy(&output.stderr).contains(message),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    fn git(&self, args: &[&str]) -> String {
        let output = Command::new("git")
            .current_dir(&self.root)
            .args(args)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8(output.stdout).unwrap().trim().to_owned()
    }

    fn commit(&self, subject: &str) {
        self.git(&[
            "add",
            "Cargo.toml",
            "Cargo.lock",
            "VERSION",
            ".github",
            "packaging",
            "src",
        ]);
        self.git(&["commit", "-m", subject]);
    }

    fn repository() -> Self {
        let fixture = Self::new();
        fixture.git(&["init", "--bare", "origin.git"]);
        fixture.git(&["init", "-b", "main"]);
        fixture.git(&["config", "user.name", "Test"]);
        fixture.git(&["config", "user.email", "test@example.invalid"]);
        fixture.write(
            "Cargo.toml",
            "[package]\nname = \"shinpi\"\nversion = \"0.1.0\"\n[dependencies]\nexample = \"1\"\n",
        );
        fixture.write("Cargo.lock", "version = 4\n\n[[package]]\nname = \"shinpi\"\nversion = \"0.1.0\"\n\n[[package]]\nname = \"example\"\nversion = \"1.0.0\"\n");
        fixture.write(".github/workflows/test.yml", "uses: actions/checkout@v4\n");
        fixture.write("VERSION", "0.1.0\n");
        fixture.write("src/main.rs", "fn main() {}\n");
        fixture.write(
            "packaging/release/program-changes.sh",
            include_str!("../../release/program-changes.sh"),
        );
        fixture.commit("Add application");
        fixture.git(&["remote", "add", "origin", "origin.git"]);
        fixture.git(&["push", "origin", "main"]);
        fixture.git(&["checkout", "-b", "dev"]);
        fixture.write(".github/workflows/feature.yml", "feature\n");
        fixture.commit("Fix device selection");
        fixture.git(&["push", "origin", "dev"]);
        fixture.git(&["checkout", "main"]);
        fixture
    }

    fn assets(&self) {
        self.write("dist/Shinpi-x86_64.AppImage", "image");
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

const GH: &str = r#"#!/bin/sh
set -eu
printf '%s\n' "$*" >> "$STUB_DIR/gh.log"
case "$1" in
    api)
        case "$*" in
            *'--input -'*) cat > "$STUB_DIR/payload.json"; cat "$STUB_DIR/release.json" ;;
            *'--method DELETE'*)
                jq --argjson id "${2##*/}" 'map(select(.id != $id))' "$STUB_DIR/assets.json" > "$STUB_DIR/remaining-assets.json"
                mv "$STUB_DIR/remaining-assets.json" "$STUB_DIR/assets.json" ;;
            *'/actions/runs/'*'/jobs?'*) cat "$STUB_DIR/jobs.json" ;;
            *'/actions/workflows/dev.yml/runs?'*) cat "$STUB_DIR/runs.json" ;;
            *'/git/ref/heads/dev'*) cat "$STUB_DIR/ref.json" ;;
            *'/assets '*)
                if [ -f "$STUB_DIR/uploaded.json" ]; then
                    jq -s 'add' "$STUB_DIR/assets.json" "$STUB_DIR/uploaded.json"
                else
                    cat "$STUB_DIR/assets.json"
                fi ;;
            *'@tsv'*'/releases?'*) jq -r '.[] | [.tag_name, .draft, .prerelease] | @tsv' "$STUB_DIR/releases.json" ;;
            *'/releases/latest'*) jq -r '.[] | select(.draft == false and .prerelease == false) | .tag_name' "$STUB_DIR/releases.json" | head -1 ;;
            *'/releases?'*) cat "$STUB_DIR/releases.json" ;;
            *) exit 2 ;;
        esac
        ;;
    release)
        if [ "$2" = view ]; then
            printf '%s\n' "https://api.github.com/repos/$GITHUB_REPOSITORY/releases/7"
        elif [ "$2" = upload ]; then
            shift 3
            while [ "$#" -gt 0 ] && [ "$1" != --repo ]; do
                jq --arg name "$1" 'map(select(.name != $name))' "$STUB_DIR/assets.json" > "$STUB_DIR/remaining-assets.json"
                mv "$STUB_DIR/remaining-assets.json" "$STUB_DIR/assets.json"
                if jq -e --arg name "$1" 'any(.[]; (.name | ascii_downcase) == ($name | ascii_downcase))' "$STUB_DIR/assets.json" >/dev/null; then
                    exit 1
                fi
                sha=$(sha256sum "$1" | cut -d ' ' -f1)
                if [ -f "$STUB_DIR/bad-digest" ]; then sha=bad; fi
                jq -n --arg name "$1" --arg digest "sha256:$sha" \
                    '{name:$name,digest:$digest,state:"uploaded"}'
                shift
            done | jq -s . > "$STUB_DIR/uploaded.json"
        fi ;;
    workflow) ;;
    *) exit 2 ;;
esac
"#;

const CURL: &str = r#"#!/bin/sh
set -eu
printf '%s\n' "$*" >> "$STUB_DIR/curl.log"
case "$*" in
    *'/releases/latest'*) cat "$STUB_DIR/tool-release.json" ;;
    *)
        while [ "$#" -gt 0 ]; do
            if [ "$1" = --output ]; then cp "$STUB_DIR/tool-asset" "$2"; exit; fi
            shift
        done
        exit 2
        ;;
esac
"#;

fn stable_assets(fixture: &Fixture) {
    for name in [
        "Shinpi-x86_64.AppImage",
        "Shinpi-x86_64.AppImage.zsync",
        "Shinpi-x86_64.flatpak",
        "Shinpi.flatpakref",
    ] {
        fixture.write(&format!("dist/{name}"), "checked package");
    }
    fixture.run(&["write-checksums"]);
}

fn base_stable(fixture: &Fixture) -> String {
    let source = fixture.git(&["rev-parse", "HEAD"]);
    fixture.git(&["tag", "v0.1.0"]);
    fixture.write(
        "releases.json",
        r#"[{"tag_name":"v0.1.0","draft":false,"prerelease":false}]"#,
    );
    source
}

#[test]
fn feature_release_requires_a_dev_merge_with_program_changes() {
    let fixture = Fixture::repository();
    let before = base_stable(&fixture);
    fixture.git(&["merge", "--no-ff", "dev", "-m", "Merge branch 'dev'"]);
    let docs_merge = fixture.git(&["rev-parse", "HEAD"]);
    fixture.git(&["push", "origin", "main"]);
    fixture.run(&["prepare", "feature", &docs_merge, &before]);
    assert_eq!(fixture.read("output"), "ready=false\n");

    fixture.git(&["checkout", "dev"]);
    fixture.write("src/main.rs", "fn main() { println!(\"ready\"); }\n");
    fixture.commit("Fix device selection");
    fixture.git(&["push", "origin", "dev"]);
    fixture.git(&["checkout", "main"]);
    fixture.git(&["merge", "--no-ff", "dev", "-m", "Merge branch 'dev'"]);
    let source = fixture.git(&["rev-parse", "HEAD"]);
    fixture.git(&["push", "origin", "main"]);
    fixture.run(&["prepare", "feature", &source, &docs_merge]);
    let release = fixture.git(&["rev-parse", "HEAD"]);
    assert!(fixture.read("output").contains("version=0.2.0"));
    assert_eq!(fixture.read("VERSION"), "0.2.0\n");
    stable_assets(&fixture);
    fixture.run(&["publish", "feature", "0.2.0", &source, &release]);
    assert_eq!(fixture.git(&["rev-parse", "origin/main"]), release);
    assert!(fixture.read("gh.log").contains("--draft=false --latest"));
}

#[test]
fn a_direct_main_update_waits_for_weekly_publication() {
    let fixture = Fixture::repository();
    let before = base_stable(&fixture);
    fixture.write("src/main.rs", "fn main() { println!(\"update\"); }\n");
    fixture.commit("Fix a dependency");
    let source = fixture.git(&["rev-parse", "HEAD"]);
    fixture.git(&["push", "origin", "main"]);
    fixture.run(&["prepare", "feature", &source, &before]);
    assert_eq!(fixture.read("output"), "ready=false\n");
    assert_eq!(fixture.read("VERSION"), "0.1.0\n");
    assert!(!fixture.root.join("gh.log").exists());
}

#[test]
fn weekly_release_reuses_cutoff_and_does_not_ship_later_commits() {
    let fixture = Fixture::repository();
    let before = base_stable(&fixture);
    fixture.git(&["tag", "release-week/2026-12-04/v0.1.2"]);
    fixture.write("src/main.rs", "fn main() { println!(\"at cutoff\"); }\n");
    fixture.commit("Fix a dependency");
    let cutoff = fixture.git(&["rev-parse", "HEAD"]);
    fixture.write("src/main.rs", "fn main() { println!(\"after cutoff\"); }\n");
    fixture.commit("Fix a later dependency");
    let later = fixture.git(&["rev-parse", "HEAD"]);
    fixture.git(&["push", "origin", "main"]);
    fixture.run(&["prepare", "weekly", &cutoff, &before]);
    let release = fixture.git(&["rev-parse", "HEAD"]);
    assert!(fixture.read("output").contains("version=0.1.3"));
    fixture.run(&["prepare", "weekly", &cutoff, &before]);
    assert_eq!(fixture.git(&["rev-parse", "HEAD"]), release);
    stable_assets(&fixture);
    fixture.run(&["publish", "weekly", "0.1.3", &cutoff, &release]);
    assert_eq!(fixture.git(&["rev-parse", "v0.1.3"]), release);
    assert!(fixture
        .git(&["show", "v0.1.3:src/main.rs"])
        .contains("at cutoff"));
    fixture.git(&["merge-base", "--is-ancestor", &later, "origin/main"]);
    assert!(fixture
        .git(&["show", "origin/main:src/main.rs"])
        .contains("after cutoff"));
    assert_eq!(fixture.git(&["show", "origin/main:VERSION"]), "0.1.3");
    fixture.run(&["prepare", "weekly", &cutoff, &before]);
    assert!(fixture.read("output").ends_with("ready=false\n"));
}

#[test]
fn successful_dev_build_deduplication_distinguishes_selected_formats() {
    let fixture = Fixture::new();
    fixture.write("runs.json", &json!({"workflow_runs":[{"id":7,"head_sha":"a".repeat(40),"conclusion":"success","display_title":"Development / appimage"}]}).to_string());
    fixture.run(&["dev-needed"]);
    assert_eq!(fixture.read("output"), "needed=false\n");
    let output = fixture
        .command(&["dev-needed"])
        .env("INCLUDE_FLATPAK", "true")
        .output()
        .unwrap();
    assert!(output.status.success());
    assert!(fixture.read("output").ends_with("needed=true\n"));
    fixture.write("runs.json", &json!({"workflow_runs":[{"id":8,"head_sha":"b".repeat(40),"conclusion":"success","display_title":"Development / appimage"}]}).to_string());
    fixture.run(&["dev-needed"]);
    assert!(fixture.read("output").ends_with("needed=true\n"));
}

#[test]
fn bump_validates_both_files_before_writing() {
    let fixture = Fixture::repository();
    let manifest = fixture.read("Cargo.toml");
    fixture.write("Cargo.lock", "invalid");
    assert!(flow::bump(
        &Context {
            root: fixture.root.clone()
        },
        "0.2.0"
    )
    .is_err());
    assert_eq!(fixture.read("Cargo.toml"), manifest);
}

#[test]
fn publication_rejects_a_commit_outside_the_reservation() {
    let fixture = Fixture::repository();
    let source = fixture.git(&["rev-parse", "HEAD"]);
    fixture.git(&["tag", "release-week/2026-12-11/v0.1.0"]);
    fixture.fails(
        &["publish", "weekly", "0.1.0", &source, &"a".repeat(40)],
        "does not match the reserved stable release",
    );
    assert!(!fixture.root.join("gh.log").exists());
}

#[test]
fn published_dev_release_is_never_modified() {
    let fixture = Fixture::new();
    fixture.assets();
    fixture.write(
        "releases.json",
        r#"[{"tag_name":"dev","draft":false,"id":7}]"#,
    );
    fixture.fails(&["draft"], "refusing to change");
    assert!(!fixture.root.join("payload.json").exists());
    assert!(!fixture.read("gh.log").contains("release upload"));
}

#[test]
fn draft_is_created_only_for_built_commit_without_a_tag() {
    let fixture = Fixture::new();
    fixture.assets();
    fixture.run(&["draft"]);
    let payload: Value = serde_json::from_str(&fixture.read("payload.json")).unwrap();
    assert_eq!(payload["draft"], true);
    assert_eq!(payload["prerelease"], false);
    assert_eq!(payload["target_commitish"], "a".repeat(40));
    assert_eq!(payload["body"], "");
    assert!(fixture.read("gh.log").contains("release upload dev"));
    assert!(!fixture.read("gh.log").contains("release create"));
}

#[test]
fn superseded_build_never_touches_draft() {
    let fixture = Fixture::new();
    fixture.write(
        "ref.json",
        &json!({"object":{"sha":"b".repeat(40)}}).to_string(),
    );
    fixture.run(&["draft"]);
    assert_eq!(fixture.read("gh.log").lines().count(), 1);
    assert!(!fixture.root.join("payload.json").exists());
}

#[test]
fn ordinary_build_removes_previous_optional_bundle() {
    let fixture = Fixture::new();
    fixture.assets();
    fixture.write(
        "releases.json",
        r#"[{"tag_name":"dev","draft":true,"id":7}]"#,
    );
    fixture.write(
        "assets.json",
        r#"[{"name":"Shinpi-x86_64.flatpak","id":8},{"name":"Shinpi-x86_64.AppImage","id":9},{"name":"Shinpi-x86_64.AppImage.zsync","id":10},{"name":"shinpi-x86_64.AppImage","id":11}]"#,
    );
    fixture.run(&["draft"]);
    let log = fixture.read("gh.log");
    assert!(log.contains("releases/assets/8 --method DELETE"));
    assert!(!log.contains("releases/assets/9 --method DELETE"));
    assert!(log.contains("releases/assets/10 --method DELETE"));
    assert!(
        log.find("releases/assets/11 --method DELETE").unwrap()
            < log.find("release upload dev").unwrap()
    );
    assert!(!log
        .lines()
        .find(|line| line.starts_with("release upload"))
        .unwrap()
        .contains("flatpak"));
}

#[test]
fn missing_assets_and_unverified_uploads_fail_the_draft() {
    let fixture = Fixture::new();
    fixture.fails(&["draft"], "Missing build asset");
    assert!(!fixture.root.join("payload.json").exists());
    fixture.assets();
    fixture.write("bad-digest", "");
    fixture.fails(&["draft"], "GitHub asset digest missing or different");
}

#[test]
fn flatpak_bundle_requires_explicit_selection_and_is_verified_after_upload() {
    let fixture = Fixture::new();
    fixture.assets();
    let output = fixture
        .command(&["draft"])
        .env("INCLUDE_FLATPAK", "true")
        .output()
        .unwrap();
    assert!(!output.status.success());
    fixture.write("dist/Shinpi-x86_64.flatpak", "flatpak");
    let output = fixture
        .command(&["draft"])
        .env("INCLUDE_FLATPAK", "true")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(fixture
        .read("gh.log")
        .contains("release upload dev Shinpi-x86_64.AppImage Shinpi-x86_64.flatpak"));
}

#[test]
fn zsync_detects_replaced_image_even_with_same_size() {
    let fixture = Fixture::new();
    fixture.write("image.AppImage", "original");
    let output = Command::new("sha1sum")
        .arg(fixture.root.join("image.AppImage"))
        .output()
        .unwrap();
    let digest = std::str::from_utf8(&output.stdout)
        .unwrap()
        .split_whitespace()
        .next()
        .unwrap();
    fixture.write(
        "image.AppImage.zsync",
        &format!("Filename: image.AppImage\nURL: image.AppImage\nLength: 8\nSHA-1: {digest}\n\n"),
    );
    fixture.run(&["check-zsync", "image.AppImage"]);
    let header = fixture.read("image.AppImage.zsync");
    fixture.write(
        "image.AppImage.zsync",
        &header.replace("URL: image.AppImage", "URL: old.AppImage"),
    );
    fixture.fails(&["check-zsync", "image.AppImage"], "download URL");
    fixture.write("image.AppImage.zsync", &header);
    fixture.write("image.AppImage", "replaced");
    fixture.fails(&["check-zsync", "image.AppImage"], "checksum mismatch");
    fixture.write("image.AppImage", "short");
    fixture.fails(&["check-zsync", "image.AppImage"], "size mismatch");
    fixture.write(
        "image.AppImage.zsync",
        &format!("Filename: other.AppImage\nLength: 5\nSHA-1: {digest}\n\n"),
    );
    fixture.fails(
        &["check-zsync", "image.AppImage"],
        "filename or size mismatch",
    );
}

fn pin_fixture() -> Fixture {
    let fixture = Fixture::new();
    fixture.write("tool-asset", "official tool asset");
    let output = Command::new("sha256sum")
        .arg(fixture.root.join("tool-asset"))
        .output()
        .unwrap();
    let digest = std::str::from_utf8(&output.stdout)
        .unwrap()
        .split_whitespace()
        .next()
        .unwrap();
    let url = "https://github.com/AppImage/appimagetool/releases/download/next/appimagetool-x86_64.AppImage";
    fixture.write("tool-release.json", &json!({"assets":[{"name":"appimagetool-x86_64.AppImage","browser_download_url":url,"digest":format!("sha256:{digest}")}]}).to_string());
    fixture.write(
        "packaging/appimage/build.sh",
        &format!("TOOL_URL=\"old\"\nTOOL_SHA=\"{}\"\n", "a".repeat(64)),
    );
    fixture
}

#[test]
fn tool_pin_and_checksum_update_together() {
    let fixture = pin_fixture();
    fixture.run(&["pin-tool"]);
    let text = fixture.read("packaging/appimage/build.sh");
    assert!(text
        .contains("TOOL_URL=\"https://github.com/AppImage/appimagetool/releases/download/next/"));
    assert!(!text.contains(&"a".repeat(64)));
    assert!(!fixture
        .root
        .join("packaging/appimage/appimagetool.pin-download")
        .exists());
    fixture.run(&["pin-tool"]);
    assert_eq!(fixture.read("packaging/appimage/build.sh"), text);
}

#[test]
fn corrupt_download_or_unexpected_url_never_changes_pin() {
    let fixture = pin_fixture();
    let initial = fixture.read("packaging/appimage/build.sh");
    fixture.write("tool-asset", "corrupt");
    fixture.fails(&["pin-tool"], "checksum does not match");
    assert_eq!(fixture.read("packaging/appimage/build.sh"), initial);
    fixture.write(
        "tool-release.json",
        &fixture
            .read("tool-release.json")
            .replace("https://github.com/", "https://example.invalid/"),
    );
    fixture.fails(&["pin-tool"], "Unexpected appimagetool download URL");
    assert_eq!(fixture.read("packaging/appimage/build.sh"), initial);
}

#[test]
fn stable_checksum_manifest_covers_only_the_release_packages() {
    let fixture = Fixture::new();
    stable_assets(&fixture);
    fixture.run(&["verify-checksums"]);
    let manifest = fixture.read("dist/SHA256SUMS");
    let names = manifest
        .lines()
        .map(|line| line.split_once("  ").unwrap().1)
        .collect::<Vec<_>>();
    assert_eq!(
        names,
        [
            "Shinpi-x86_64.AppImage",
            "Shinpi-x86_64.AppImage.zsync",
            "Shinpi-x86_64.flatpak",
            "Shinpi.flatpakref",
        ]
    );
    fixture.write("dist/Shinpi-x86_64.AppImage.zsync", "changed");
    fixture.fails(&["verify-checksums"], "SHA256SUMS does not match");
}

#[test]
fn flatpakref_preserves_update_identity_and_public_key() {
    let fixture = Fixture::new();
    fixture.write("flatpak-repo/shinpi.gpg", "public key");
    fs::create_dir(fixture.root.join("dist")).unwrap();
    fixture.run(&["flatpakref"]);
    let text = fixture.read("dist/Shinpi.flatpakref");
    for line in [
        "Name=io.github.yrmuq.shinpi\n",
        "Branch=stable\n",
        "Url=https://yrmuq.github.io/shinpi/\n",
        "GPGKey=cHVibGljIGtleQ==\n",
        "RuntimeRepo=https://dl.flathub.org/repo/flathub.flatpakrepo\n",
    ] {
        assert!(text.contains(line), "{text}");
    }
}

#[test]
fn invalid_readings_fail_the_cli() {
    let fixture = Fixture::new();
    for (input, success) in [
        (r#"{"devices":[],"warnings":[]}"#, true),
        (r#"{"devices":[],"warnings":{}}"#, false),
    ] {
        let mut child = fixture
            .command(&["check-readings"])
            .stdin(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(input.as_bytes())
            .unwrap();
        assert_eq!(child.wait_with_output().unwrap().status.success(), success);
    }
}
