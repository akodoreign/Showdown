# Offline character decal check (v0.91)

Optional Rust counterpart to `node --test tools/playtest/decal-v2-character.mjs`.
The original command and Node fallback remain unchanged; no release, packaging,
CI or game-runtime integration is required. The Rust binary reads the checkout
from its working directory, takes no inputs on stdin, and writes no files.
It returns 0 and prints the test title on success, or returns 1 and prints a
rule and context to stderr on failure. For the Node reporter, keep using Node.

## Build and run

From the Showdown root in Windows Git Bash, with Cargo 1.95.0 on `PATH`:

```bash
scratch="$HOME/AppData/Local/hermes/cache/scratch/showdown-rust-v091"
mkdir -p "$scratch"
export CARGO_HOME="$(cygpath -am "$scratch/cargo")"
export CARGO_TARGET_DIR="$(cygpath -am "$scratch/target")"
manifest=tools/character-decal-check/Cargo.toml
cargo fetch --locked --manifest-path "$manifest"   # first time, if uncached
cargo test --locked --offline --manifest-path "$manifest"
cargo build --release --locked --offline --manifest-path "$manifest"
"$scratch/target/release/character-decal-check.exe"
```

On a machine without Cargo, use official Rustup with `RUSTUP_HOME` and
`CARGO_HOME` pointing outside the checkout and `--no-modify-path`. This port was
verified with `1.95.0-x86_64-pc-windows-gnu` in the scratch directory. The GNU
Rustup installer was checked against Rust's published `.sha256` file before
execution. Run the tool with only trusted checkout assets; it does not fetch data.

## Reproduce the parity check

- Rust Anything **v5.1.1**, official `erkamyaman/rust-anything` tag, peeled source
  commit `4f8ec1058b4f1daddb42799f23387c3484926ec9`.
- Windows release asset: `rust-anything-v5.1.1-x86_64-pc-windows-msvc.zip`.
  Verify its SHA-256 against the official `SHA256SUMS` before extracting it to
  scratch. The verified asset digest was
  `cc363391d5f7bc785cc06431e7f2dfa38e08fa8c63a25be960963d62ccf65ee9`.
- Node v26.13.0 and Python 3.14.9 were used. Python is only needed for parity.

```bash
ra="$scratch/ra/rust-anything-v5.1.1-x86_64-pc-windows-msvc/rust-anything.exe"
python -B tools/character-decal-check/parity.py \
  "$(cygpath -am "$scratch/target/release/character-decal-check.exe")" \
  --rust-anything "$(cygpath -am "$ra")" --scratch "$(cygpath -am "$scratch")"
```

The harness executes Rust Anything's documented `app record` and `app replay`
workflow in a temporary directory outside the checkout. It records the unmodified
Node validator, replays Node as a control, then replays the compiled Rust binary
with no JavaScript dispatch. The installed assets cover all 32 options. There are
18 isolated failures covering missing/malformed placements, body pin/digest,
malformed GLB JSON, missing valid skin, invalid default/ID, atlas/field digests,
projection size/coverage/meshes/material/cell pin/basis, and option count. All
mutations apply only to disposable fixture files.

The comparison checks exit status and the first validation rule that failed. An
adapter maps the Node TAP assertion's source location to a stable rule and checks
Rust's corresponding diagnostic. It does not compare reporter decorations,
timings or stack traces. Parity covers Showdown's local manifest schema and the
fixtures above, not arbitrary off-schema JS type coercion or remote file URLs.

Verified at Showdown `dd2ec0fb06a27411813f3a53dc126b46627c9604`: Node control
**19/19**, Rust release **19/19**, Rust unit test, `cargo fmt --check`, and
`cargo clippy --locked --offline --all-targets -- -D warnings` passed.
