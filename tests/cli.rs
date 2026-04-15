//! Black-box CLI tests. Run the compiled binary via the cargo-provided
//! `CARGO_BIN_EXE_dns-lookup` env var and assert on stdout/stderr/exit.
//!
//! These tests cover:
//!   - `--help` and `--version` exit cleanly
//!   - missing positional → exit 2
//!   - invalid record type → exit 2
//!   - invalid `--resolver` IP → exit 2
//!   - `--timeout-ms 0` → exit 2
//!
//! Real network lookups live in `integration_network` behind `#[ignore]`.

use std::process::Command;

fn bin() -> Command {
    Command::new(env!("CARGO_BIN_EXE_dns-lookup"))
}

#[test]
fn help_exits_zero_and_mentions_options() {
    let out = bin().arg("--help").output().unwrap();
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("dns-lookup"));
    assert!(stdout.contains("--type"));
    assert!(stdout.contains("--resolver"));
    assert!(stdout.contains("--protocol"));
}

#[test]
fn version_exits_zero() {
    let out = bin().arg("--version").output().unwrap();
    assert!(out.status.success());
}

#[test]
fn missing_name_exits_two() {
    let out = bin().output().unwrap();
    assert_eq!(out.status.code(), Some(2));
}

#[test]
fn invalid_record_type_exits_two() {
    let out = bin()
        .args(["example.com", "--type", "BOGUS"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
}

#[test]
fn bad_resolver_ip_exits_two() {
    let out = bin()
        .args(["example.com", "--resolver", "not-an-ip"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("--resolver") || stderr.contains("not an IP"));
}

#[test]
fn zero_timeout_exits_two() {
    let out = bin()
        .args(["example.com", "--timeout-ms", "0"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
}

// Real network tests. Marked #[ignore] so the default `cargo test` run is
// fully offline. Run with `cargo test -- --ignored` if you want to hit the
// public internet.

#[test]
#[ignore]
fn network_a_lookup_example_com() {
    let out = bin()
        .args(["example.com", "--type", "A"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0));
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("answered by"));
}
