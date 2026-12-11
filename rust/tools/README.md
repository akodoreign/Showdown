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
20 seconds. It waits for 60 seconds of observed HEAD stability before the first
build and any later rebuild. With an already published build, editing, adding,
or deleting only the spotlight reopens the tour without compiling. Spotlight
changes during a pending build are picked up at the next successful launch.

Builds use `cargo build --release -p rokugan-app --locked --offline -j 2` at
below-normal priority, in the private cache `rust/target/live-demo/cargo`
so Cargo never overwrites the in-use executable. The first build in that cache
can take longer; later builds reuse it. Only a successful build replaces the
normal release executable. A failed build leaves the running demo alone and
prints an error summary; details are in `rust/target/live-demo/build.log`.
`rust/tour-build-status.json` is generated status for the tour overlay, not a file
to commit. Press Ctrl-C in the watcher console to close its demo and cancel any
running build. Do not run another build to the normal release output or open the
tour manually while the watcher manages it.

For a read-only single poll and CPU-only tests:

```text
python rust/tools/live_demo.py --once
python -B -m unittest discover -s rust/tools -p test_live_demo.py
```
