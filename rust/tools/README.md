# Live demo watcher (Windows)

From the repository root, run **one** of these commands:

```text
.\rust\target\release\rokugan-app.exe --tour
python rust/tools/live_demo.py
```

The first command opens an already-built tour directly. Close that window before
using the watcher; the watcher manages only the process it launches. Git needs
to be on `PATH`; the watcher uses `~/.cargo/bin/cargo.exe` or `cargo.exe` on `PATH`.

The watcher polls working-checkout Git HEAD and `rust/tour-spotlight.json` every
20 seconds. At startup it builds right away unless it can launch an image verified
for the current HEAD. It first tries any existing release executable with a
bounded, non-window `--help` probe. If the help lists `--tour`, the watcher opens
it immediately. Only a prior watcher publication with both matching executable
bytes and the current SHA skips the build. Other tour-capable images are labeled
as cached and stay open while the watcher builds; pre-tour images are not opened.

Later HEAD changes wait for 60 seconds of observed stability, capped at 300
seconds from the first observed pending change (or until an active build finishes
if it's still running). The console flushes a status line at each transition,
not every poll. With a known tour executable, editing, adding, or deleting only
the spotlight reopens the tour without compiling. Spotlight changes during a
pending build are picked up at the next successful launch.

Builds use `cargo build --release -p rokugan-app --locked --offline -j 2` at
below-normal priority, in the private cache `rust/target/live-demo/cargo`
so Cargo never overwrites the in-use executable. Before each build, the watcher
requires at least 10 GiB of available physical RAM and skips the poll if it sees
another `cargo.exe` or `rustc.exe` outside its process tree. It retries on the
next poll and refreshes the RAM wait message at most once a minute. While
building it holds `rust/target/.live_demo_build.lock`, with a once-a-minute
heartbeat; a dead owner or a heartbeat at least 15 minutes old can be reclaimed.
These checks do not reserve RAM or prevent a manual build from starting later.

The first build in that cache can take longer; later builds reuse it. Only a
successful build replaces the normal release executable. A failed build leaves
the running demo alone and prints an error summary; details are in
`rust/target/live-demo/build.log`.
`rust/tour-build-status.json` is generated status for the tour overlay, not a file
to commit. Press Ctrl-C in the watcher console to close its demo and cancel any
running build. Do not run another build to the normal release output or open the
tour manually while the watcher manages it.

For a read-only single poll and CPU-only tests:

```text
python rust/tools/live_demo.py --once
python -B -m unittest discover -s rust/tools -p test_live_demo.py
```
