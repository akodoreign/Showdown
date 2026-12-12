//! Bake the build identity once. The watcher status file never changes it.
use std::{
    env,
    path::Path,
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

fn git(args: &[&str]) -> Option<String> {
    let res = Command::new("git").args(args).output().ok()?;
    res.status
        .success()
        .then(|| String::from_utf8_lossy(&res.stdout).trim().to_owned())
}

fn main() {
    // Unoptimized preview playback exceeds MSVC's 1 MiB main-thread stack.
    // RUST_MIN_STACK applies to spawned Rust threads, not the process entry.
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows")
        && env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc")
        && env::var("OPT_LEVEL").as_deref() == Ok("0")
    {
        println!("cargo:rustc-link-arg-bins=/STACK:16777216");
    }
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=src");
    println!("cargo:rerun-if-changed=Cargo.toml");
    for var in ["ROKUGAN_TOUR_BUILD_SHA", "ROKUGAN_TOUR_BUILD_SUBJECT"] {
        println!("cargo:rerun-if-env-changed={var}");
    }
    // Track the resolved ref as well as HEAD (ordinary commits do not rewrite
    // symbolic HEAD). --git-path handles a linked working tree's common dir.
    let symbolic = git(&["symbolic-ref", "-q", "HEAD"]);
    for entry in [Some("HEAD"), Some("packed-refs"), symbolic.as_deref()]
        .into_iter()
        .flatten()
    {
        if let Some(path) = git(&["rev-parse", "--path-format=absolute", "--git-path", entry])
            && Path::new(&path).is_file()
        {
            println!("cargo:rerun-if-changed={path}");
        }
    }
    let head = git(&["show", "-s", "--format=%h%n%s", "HEAD"]);
    let (git_sha, git_subject) = head
        .as_deref()
        .and_then(|s| s.split_once('\n'))
        .unwrap_or(("unknown", "no commit metadata"));
    let sha = env::var("ROKUGAN_TOUR_BUILD_SHA")
        .ok()
        .filter(|s| !s.is_empty());
    let sha = sha
        .as_deref()
        .map_or(git_sha, |s| s.get(..s.len().min(12)).unwrap_or("unknown"));
    let subject = env::var("ROKUGAN_TOUR_BUILD_SUBJECT").unwrap_or_else(|_| git_subject.into());
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    println!(
        "cargo:rustc-env=ROKUGAN_TOUR_SHA={}",
        sha.lines().next().unwrap_or("unknown")
    );
    println!(
        "cargo:rustc-env=ROKUGAN_TOUR_SUBJECT={}",
        subject.lines().next().unwrap_or("no subject")
    );
    println!("cargo:rustc-env=ROKUGAN_TOUR_BUILT={}", utc(seconds));
}

fn utc(seconds: u64) -> String {
    let mut days = seconds / 86_400;
    let leap = |y| y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
    let mut year = 1970;
    while days >= 365 + u64::from(leap(year)) {
        days -= 365 + u64::from(leap(year));
        year += 1;
    }
    let mut month = 1;
    for length in [
        31,
        28 + u64::from(leap(year)),
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ] {
        if days < length {
            break;
        }
        days -= length;
        month += 1;
    }
    format!(
        "{year:04}-{month:02}-{:02} {:02}:{:02}:{:02} UTC",
        days + 1,
        seconds / 3600 % 24,
        seconds / 60 % 60,
        seconds % 60
    )
}
