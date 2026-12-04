# Rokugan Showdown for Windows x64

Extract **the entire ZIP** to a local folder and open **Rokugan Showdown.exe**. For the offline attract tour, double-click **Play Demo.bat** or run `& '.\Rokugan Showdown.exe' --demo` in PowerShell. This opens the bundled `game\demo.html` in the same native window. Do not move the EXE away from `game\` or `WebView2Loader.dll`.

The launcher is native Rust. The original WebGL game runs inside Microsoft Edge WebView2, not Electron or an external browser. Players need 64-bit Windows 10/11, a working WebGL 2 graphics driver, and the [Microsoft Edge WebView2 Evergreen Runtime (x64)](https://developer.microsoft.com/microsoft-edge/webview2/). If the runtime is missing, install it first; Microsoft offers an Evergreen Standalone Installer for offline machines. The bundled x64 loader DLL is **not** the runtime. No Node, Python, Rust toolchain, server or internet connection is required to play.

The launcher serves the extracted game at an in-process WebView2 origin (`https://showdown.game/`); it does not bind a TCP port. It only resolves local game GET/HEAD requests, checks canonical file containment, supports media byte ranges, and denies external navigation, pop-ups, privileged permissions and downloads. The page has a local-only content security policy and no native IPC bridge. WebView2 saves game preferences in `%LOCALAPPDATA%\Rokugan Showdown\WebView2`.

## Build from a committed revision

On Windows x64, install Git, Python 3.12+, Rust with the **`x86_64-pc-windows-gnu`** host/target, and 64-bit MinGW-w64 GCC/binutils on `PATH`. The build uses `Cargo.lock` and does not use Node/npm. From the repository root in PowerShell:

```powershell
python tools\build_windows.py --commit HEAD Rokugan-Showdown.91-Windows-x64.zip
Get-FileHash .\Rokugan-Showdown.91-Windows-x64.zip -Algorithm SHA256
```

Both the Rust source **and** game files come from the specified commit, not local edits. Git writes the selected assets directly to a ZIP without staging an extra copy of the game; the package includes the original True3D fighter bodies, live rigs, weapons, demo and credits. The packager records the full SHA and Cargo version in `game\build.json`, checks the ZIP's CRCs and the 2 GiB limit, writes a `.zip.sha256` sidecar, and refuses to overwrite an existing output. Set `CARGO_TARGET_DIR` to an absolute directory to reuse compiled dependencies between releases.

The full package also includes the wardrobe catalog and outfits, fitted hair and headwear, decal assets, and the bundled motion pack — 68 clip sets retargeted to the committed fighter models, with the full licensing record in `game\CREDITS.md`. Packaging fails before compilation if a roster member lacks an original True3D model, rig or referenced weapon.

## Developer checks

```powershell
cargo test --locked --release --target x86_64-pc-windows-gnu --manifest-path desktop\Cargo.toml
python desktop\tests\test_package.py
cargo install --locked --git https://github.com/akodoreign/rust-anything --rev a17a9e7060e2e0ece83c6fe93dce5aa0f43e0d13 rust-anything
python desktop\tests\verify_port.py 'C:\extracted\Rokugan Showdown.exe'
```

The last check needs Node 22+, `npm install --prefix tools\playtest`, WebView2 and the `.010` commit in local Git history. It uses the **pinned fork's `app record`** to run twelve requests against the actual `.010` Electron protocol handler (with the OS window and final file read mocked). It compares the captured outputs to `desktop/tests/protocol.tsv`, then replays them **in the compiled Rust launcher** against a tiny fixture containing uniquely identifiable files. It verifies paths, queries, percent decoding, HEAD/GET, status codes and denial of a foreign host (now blocked before dispatch by CSP). Neither the verification toolkit nor the reference JavaScript is shipped.

For the GUI smoke test, extract the release ZIP, install `playwright-core` via `npm install --prefix tools\playtest`, then:

```powershell
node tools\playtest\desktop.js 'C:\extracted\Rokugan Showdown.exe' (git rev-parse HEAD)
```

It launches the **actual EXE**, checks the packaged commit, the title screen's two Outfit 1 previews, all 60 catalog entries, and an offline demo match with two mounted wardrobe looks. Only this test enables a loopback debugger and uses temporary WebView2 profiles. Normal launches do neither.
