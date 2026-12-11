// Copyright (C) 2026 yrmuq
// SPDX-License-Identifier: GPL-3.0-or-later

use shinpi_tools::{checks, draft, flow, notes, pins, Context, Result};
use std::io::{self, Read};
use std::path::Path;

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let context = Context {
        root: std::env::current_dir()?,
    };
    match args.as_slice() {
        ["prepare", mode, source, before] => flow::prepare(&context, mode, source, before),
        ["publish", mode, version, source, commit] => flow::publish(&context, mode, version, source, commit),
        ["write-checksums"] => flow::checksums(&context, false),
        ["verify-checksums"] => flow::checksums(&context, true),
        ["dev-needed"] => draft::needed(&context),
        ["draft"] => draft::update(&context),
        ["pin-tool"] => { pins::update(&context)?; Ok(()) },
        ["check-zsync", path] => checks::zsync(&context, Path::new(path)),
        ["flatpakref"] => checks::flatpakref(&context),
        ["check-readings"] => checks::readings(&stdin()?),
        ["notes", mode @ ("deps" | "commits")] => {
            let input = stdin()?;
            let body = if *mode == "deps" { notes::deps(&input) } else { notes::commits(&input) };
            if body.is_empty() { return Err("Release notes are empty".into()); }
            print!("{body}");
            Ok(())
        }
        _ => Err("Expected prepare, publish, draft, write-checksums, verify-checksums, pin-tool, check-zsync, flatpakref, check-readings or notes".into()),
    }
}

fn stdin() -> Result<String> {
    let mut input = String::new();
    io::stdin().read_to_string(&mut input)?;
    Ok(input)
}

fn main() {
    if let Err(error) = run() {
        eprintln!("{error}");
        std::process::exit(1);
    }
}
