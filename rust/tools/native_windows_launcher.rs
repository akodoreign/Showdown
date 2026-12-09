//! Native portable entry point for builds whose app still has a build-time root fallback.
use std::{env, io, path::Path, process::{Command, ExitCode}};

fn launch() -> io::Result<i32> {
    let exe = env::current_exe()?;
    let root = exe.parent().ok_or_else(|| io::Error::other("launcher has no parent directory"))?;
    // Audio discovery starts next to the child executable, then falls back to cwd.
    // Fail closed rather than silently find an external audio pack.
    if !root.join(Path::new("assets/sfx/sfx.json")).is_file() {
        return Err(io::Error::other("assets/sfx/sfx.json missing; extract the entire ZIP first"));
    }
    Command::new(root.join("rokugan-app.exe"))
        .env("ROKUGAN_ROOT", root)
        .args(env::args_os().skip(1))
        .status()
        .map(|status| status.code().unwrap_or(1))
}

fn main() -> ExitCode {
    match launch() {
        Ok(code) => std::process::exit(code),
        Err(error) => {
            eprintln!("Rokugan Showdown: {error}");
            ExitCode::FAILURE
        }
    }
}
