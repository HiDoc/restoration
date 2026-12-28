use ecosim_bevy::run;
#[cfg(not(target_arch = "wasm32"))]
use ecosim_bevy::{run_with_capture, run_with_capture_options};

fn main() {
    #[cfg(not(target_arch = "wasm32"))]
    if std::env::args().any(|arg| arg == "--headless-smoke") {
        if let Err(error) = ecosim_bevy::headless_smoke() {
            eprintln!("Headless smoke failed: {error}");
            std::process::exit(1);
        }
        return;
    }

    #[cfg(not(target_arch = "wasm32"))]
    if let Some(index) = std::env::args().position(|arg| arg == "--capture-detail") {
        let path = std::env::args().nth(index + 1);
        let Some(path) = path else {
            eprintln!("--capture-detail requires a PNG output path");
            std::process::exit(2);
        };
        run_with_capture_options(Some(path.into()), true);
        return;
    }

    #[cfg(not(target_arch = "wasm32"))]
    if let Some(index) = std::env::args().position(|arg| arg == "--capture") {
        let path = std::env::args().nth(index + 1);
        let Some(path) = path else {
            eprintln!("--capture requires a PNG output path");
            std::process::exit(2);
        };
        run_with_capture(Some(path.into()));
        return;
    }

    run();
}
