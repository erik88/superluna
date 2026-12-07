//! Headless play: everything agents and CI need, with no window.

mod content;
mod measure;
mod observe;
mod protocol;
mod replay;

pub use content::Content;
pub use measure::{
    MeasureRow, encode_png_rgb, flat_arena, format_csv, render_frame_rgb, run_measure, run_render,
};
pub use observe::{ascii_view, observe};
pub use protocol::Session;
pub use replay::{CHECKPOINT_EVERY, Replay, ReplayCheck, parse_inputs};
