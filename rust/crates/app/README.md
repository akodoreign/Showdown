# Native Showdown app

## Launch the showcase

From `rust/`:

```sh
cargo run --release --locked --offline -p rokugan-app -- --tour
```

Or run `target/release/rokugan-app.exe --tour` after building. The tour starts
immediately and loops in this order: CPU vs CPU, Move Gallery, Menus, Story,
Set-piece Glance. Press **Space** or **Right Arrow** to skip the current segment.
Close the window to stop. `--seed N` changes the deterministic rotation;
`--tour-audio` enables sound using your audio settings (`--no-audio` overrides
it). The regular title-menu Attract tour is unchanged.

To open on a visual change, put `tour-spotlight.json` in `rust/` before launch:

```json
{"fighter":"mitsue","clips":["stHeavy","crHeavy"],"stage":"scorpion_rooftops","note":"Mitsue tanto read restored"}
```

Use roster and arena IDs, and the same clip IDs as `--preview`. The spotlight
runs once, then the normal rotation starts. Missing or invalid files are logged
and fall back to the normal order. The tour never saves gameplay/story progress.

The overlay shows the executable's build identity and UTC build time. For an
external watcher, `--tour-status PATH` selects a status JSON file (default:
`rust/tour-build-status.json`). The watcher writes version-1 JSON; a `failed`
status displays its `message` without relaunching the old window. An `ok`
status or an absent file clears the warning.

```json
{"schema_version":1,"status":"failed","sha":"0123456789abcdef0123456789abcdef01234567","message":"build failed at 0123456789ab"}
```
