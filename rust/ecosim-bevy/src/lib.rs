pub(crate) mod landscape;
mod persistence;

#[cfg(not(target_arch = "wasm32"))]
mod headless;

mod app;

pub use app::{run, run_with_capture, run_with_capture_options};

#[cfg(not(target_arch = "wasm32"))]
pub use headless::headless_smoke;
