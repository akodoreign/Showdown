//! rokugan-render: the U4 winit + wgpu renderer for Rokugan Showdown.
//!
//! * [`assets`] — fighter / arena GLB loading (mesh, baseColor texture,
//!   js/arena.js stage placement), GPU-free.
//! * [`skin`] — joint palettes (`&[Mat4]`, 65 Mixamo joints) and a
//!   procedural test pose.
//! * [`camera`] — lens-shifted reverse-Z camera and the zooming
//!   fighting-game side camera.
//! * [`arenas`] — the arena table and per-arena lighting environments.
//! * [`gpu`] — [`Renderer`]: shadow map, 4x MSAA HDR pass (sky, arena,
//!   skinned toon/rim-lit fighters, fog), ACES post; windowed or headless
//!   (render to PNG).
//! * [`app`] — a small winit application driver for interactive viewing.

pub mod app;
pub mod arenas;
pub mod assets;
pub mod backdrop;
pub mod camera;
#[path = "fx/dragon.rs"]
pub mod dragon;
pub mod garment;
pub mod gpu;
pub mod kaiu;
pub mod ponytail;
pub mod skin;
pub mod steppe;

pub use arenas::{ARENAS, ArenaDef, Environment, arena_def};
pub use assets::{ArenaAsset, FighterAsset, TextureImage, repo_root};
pub use camera::{Camera, FightCamera, FighterFrame, Framing, frame_fighters};
pub use gpu::{ArenaId, FighterId, FighterInstance, FrameScene, RenderError, Renderer, WireRect};
