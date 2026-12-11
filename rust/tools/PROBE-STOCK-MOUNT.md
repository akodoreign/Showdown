# Stock JS roster mount probe

From a tooling checkout, point Node at a **separate, pinned** Showdown archive with `js/`, `vendor/`, and stock assets. No packages, renderer, network server, or Cargo are needed. Use a Node release with `node:module` synchronous `registerHooks` (verified on Node 26.13.0).

```sh
node rust/tools/probe_stock_mount.mjs "$ARCHIVE" "$REVISION" > stock.json
node rust/tools/probe_stock_mount.mjs "$ARCHIVE" "$REVISION" --legacy-names > bridge.json
STOCK_PROBE_ARCHIVE="$ARCHIVE" STOCK_PROBE_REVISION="$REVISION" node --test rust/tools/test_probe_stock_mount.mjs
```

The default leaves the loaded model as Three returned it and reports the first failure for each fighter. `--legacy-names` is a counterfactual: after verifying the GLB against the receipt and comparing `Body_Base` joint order to the loaded rig, it strips the literal `mixamorig:` prefix from those in-memory joints and presents the corresponding armor socket to the Match. It rejects ambiguous names instead of silently picking a bone. Both modes use the same runtime modules and archive bytes. The bridge does not change any GLB, source, receipt, track name, or `targetSha256` on disk or when fetched. Neither mode exports parity vectors or certifies production playback.

The JSON records input SHA-256 pins, authored/Three/legacy joint names, and exact missing file paths. A successful mount must construct a production self-Match with independent bones in both slots, get through the intro into neutral fight playback, and verify the relevant armor/ink mounts. The first applicable local motion per fighter calls the production `nativeRecord` hash guard as a separate observation; rejection does not convert a successful mount into a mount error. A mount, asset, or input read failure exits `2`; CLI misuse exits nonzero. Check the input pins against the intended archive: the revision argument is a label, not an attestation by itself.

The archive-enabled test is a regression for the stock 65-joint roster and stale local records at `dda7eb5da08bdfa917d9194c61eed3e5f434c6ee`. The other tests do not need stock assets.
