//! dns-lookup — a small, readable DNS lookup CLI in Rust.
//!
//! See `cli.rs` for the user-facing argument surface and the top-level
//! README for a feature tour. main.rs is the wiring layer: parse args →
//! build resolver → query → format → exit code.

mod cli;
mod color;
mod formatter;
mod resolver;

use std::process::ExitCode;
use std::time::{Duration, Instant};

use clap::Parser;

use crate::cli::Cli;
use crate::color::Palette;
use crate::resolver::{build_resolver, lookup, LookupOutcome};

fn main() -> ExitCode {
    let cli = match Cli::try_parse() {
        Ok(c) => c,
        Err(e) => {
            let _ = e.print();
            return match e.kind() {
                clap::error::ErrorKind::DisplayHelp
                | clap::error::ErrorKind::DisplayVersion => ExitCode::from(0),
                _ => ExitCode::from(2),
            };
        }
    };

    if cli.timeout_ms == 0 {
        eprintln!("dns-lookup: --timeout-ms must be >= 1");
        return ExitCode::from(2);
    }

    match run_blocking(cli) {
        Ok(code) => ExitCode::from(code),
        Err(msg) => {
            eprintln!("dns-lookup: {msg}");
            ExitCode::from(2)
        }
    }
}

fn run_blocking(cli: Cli) -> Result<u8, String> {
    let timeout = Duration::from_millis(cli.timeout_ms);
    let kinds = cli.r#type.expand();

    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .map_err(|e| format!("failed to build tokio runtime: {e}"))?;

    let (resolver, server_label) =
        build_resolver(cli.resolver.as_deref(), cli.protocol, timeout)?;

    let started = Instant::now();
    let records = rt.block_on(async { lookup(&resolver, &cli.name, &kinds).await })?;
    let elapsed = started.elapsed();

    let outcome = LookupOutcome {
        records,
        server: server_label,
        duration: elapsed,
    };

    let palette = Palette::auto();
    let rendered = formatter::format(cli.format, &cli.name, &outcome, &palette);
    print!("{rendered}");

    // Exit code contract:
    //   0 — at least one record returned
    //   1 — query succeeded but found nothing (NXDOMAIN/NoData)
    //   2 — bad args / network error (handled elsewhere)
    if outcome.records.is_empty() {
        Ok(1)
    } else {
        Ok(0)
    }
}
