# `rokugan-ui` (U7)

`Ui::init(asset_root)`, `resize([physical_width, physical_height], native_scale)`,
`set_raw_input`, `render(&AppFlow) -> FrameAction`, `take_output` and `context`
are the host interface. `Painter` consumes the egui meshes on wgpu 31. The
host owns the one winit window, match/arcade state, audio, video settings,
persistence, and renderer. Nothing in `Ui` advances the simulation.

## Integrating in U8

1. Init with a root containing `art/True3d/roster-receipt.json`,
   `art/True3d/wardrobe/catalog.json`, and `assets/arenas`. Ship those manifests
   with the Rust release. Neutral `assets/busts` and `assets/stages` thumbnails
   load once; missing/undecodable images use a monogram instead.
2. Build `egui_winit::State::new(ui.context().clone(), egui::ViewportId::ROOT,
   &window, Some(window.scale_factor() as f32), window.theme(), None)` (pass
   the `Window` as the display handle). Forward window events with
   `on_window_event`. On resize and scale-factor events call `Ui::resize`.
   Each frame call `ui.set_raw_input(bridge.take_egui_input(window))`. For
   rebinding, pass the fresh, non-repeat physical `KeyCode` separately in
   `AppFlow::key_pressed`; do not forward that key to combat while binding.
3. Sample `InputHub::menu_nav()` as a **pulse** once per 60 Hz poll, not a held
   state. If drawing at a different rate, OR pulses until consumed and clear
   them immediately after `render`; never replay the same pulse on later draws.
   Native arrow/Enter/Escape also work via `RawInput`. On the character grid,
   Start cycles an outfit (Page Up/Down on keyboard). The Versus, CPU and Dojo
   screens lock P1 then P2; Arcade only locks the traveler. The host owns the
   Arcade opponent route; the setup P2 field is a valid fallback, not the route.
4. Pass the current `Screen`, `mode`, borrowed `sim::Match` and latest committed
   settings into `AppFlow`. Drive `Screen::Results` once `Match::over` is true.
   For hit/block labels retained through hitstop, capture feedback from match
   hooks and pass it in `AppFlow::feedback` until the transient expires. HUD
   also sees simulation hitstun/blockstun directly. Retain last `MatchSetup`
   for restart/rematch. `Training(CycleDummy)` should cycle
   `none → crouch → block → jump → attack`; write `TrainState::dummy` and reset
   `dummy_t`. `ToggleHitboxes` flips `TrainState::boxes`; the host chooses how
   to render them. `Step` advances exactly one fixed tick and returns to hold.
   In live combat, route only pause/back to the UI unless the dojo controls have
   focus; don't route attack buttons into dojo menu confirmation by default.
5. On `ApplySettings(settings)`, apply `audio.apply_settings(settings.audio.clone())`
   (music/SFX/voice/UI buses), `input.set_config(settings.input.clone())`, and
   host display changes. Persist the serde `Settings` under the host's settings
   directory; other Options edits are local until Apply. Options returns to the
   entry screen. Render outfit IDs are included in the match request; the
   existing renderer does not yet equip wardrobe overlays. The browse screen
   shows the fighter portrait and catalog metadata, not an outfit mesh preview.
6. Use `Screen::Tour` with `tour_segment` from the host scheduler. `TourAdvance`
   skips to the next host segment; Back exits to Title. The overlay neither
   spawns CPU demos nor schedules them; U8 owns both.

## Same-window render hook

`eframe` was not added: it would take over window integration, and its
`egui-wgpu 0.38` backend uses wgpu 30, while `rokugan-render` uses wgpu 31.
This crate instead uses egui/egui-winit 0.38 and a wgpu 31 mesh painter. The
current Renderer owns its device, queue, surface and presentation privately.
U7 doesn't change it. When U8/renderer ownership adds a post-tonemap hook,
call the following while the final single-sample color view and encoder are
still available, **before submit/present** (not after `Renderer::render`):

```rust,ignore
// Init using the final view's format once per device/format.
let mut overlay = rokugan_ui::Painter::new(device, final_format);

// Render UI in RedrawRequested. Always take output and retain texture deltas
// across skipped paints. Feed any pending delta into the next paint.
let action = ui.render(&flow);
let mut frame = ui.take_output().unwrap();
bridge.handle_platform_output(window, frame.platform_output);
let triangles = ui.context().tessellate(frame.shapes, frame.pixels_per_point);
// After 3D tonemap/resolve, inside the host's post-tonemap seam:
overlay.paint(device, queue, &mut encoder, final_view, pixel_size,
              frame.pixels_per_point, &triangles, &mut frame.textures_delta);
// Submit the same encoder and present the same surface image.
```

The painter loads existing color, applies each incremental texture update in
order, scales scissors from points to pixels, and frees retired textures
once the pass is encoded. GPU buffer capacity is reused across frames. It
supports the mesh and managed-texture subset used by this UI, not arbitrary
epaint callbacks. Recreating the painter/device requires a fresh `Ui`
context (egui will not normally resend all textures). Do not drop an
unapplied `TexturesDelta`: egui has a debug assertion for that; explicitly
clear it only in deliberately non-painting tests.

## Verification

`cargo test -p rokugan-ui --offline` includes real manifests, fonts, DPI,
MenuNav flow, scripted mouse input, title layout bounds, and serde settings.
`cargo test -p rokugan-ui --offline --test gpu -- --ignored` exercises actual
GPU-pixel readback; it checks a HiDPI draw and preserved scene color outside
its bounds. The GPU check uses an offscreen solid base, not the live renderer
or a swapchain. No production winit window has been verified by U7.
