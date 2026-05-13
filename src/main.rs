mod chunks;
mod decryption;
mod decompressor;
mod reader;
mod state;
mod image_bank;

use state::AppState;
use std::time::Instant;

pub const GIT_HASH: &str = env!("GIT_HASH");

pub fn timestamp() -> String {
    chrono::Local::now().format("[%H:%M:%S]").to_string()
}

#[macro_export]
macro_rules! log {
    ($($arg:tt)*) => {
        println!("{} {}", $crate::timestamp(), format!($($arg)*))
    };
}

fn main() {
    #[cfg(windows)]
    unsafe {
        windows::Win32::UI::HiDpi::SetProcessDpiAwarenessContext(
            windows::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
        )
        .ok();
    }

    let input_path = match pick_file() {
        Some(path) => path,
        None => {
            eprintln!("No file selected.");
            return;
        }
    };

    let mut app_state = AppState::default();

    if let Err(error) = reader::exe::read_exe(&input_path, &mut app_state) {
        eprintln!("Error reading file: {error}");
        return;
    }

    let image_count = app_state.image_bank.images.len();
    if image_count == 0 {
        log!("No images found in image bank.");
        return;
    }

    log!("Found {} images. Select an output folder.", image_count);

    let output_directory = match pick_folder() {
        Some(path) => path,
        None => {
            eprintln!("No folder selected.");
            return;
        }
    };

    let start_time = Instant::now();
    image_bank::dump_images(&app_state.image_bank, &output_directory);
    let elapsed_seconds = start_time.elapsed().as_secs_f64();

    println!("Dumped Images in {:.2} seconds", elapsed_seconds);
}

fn pick_file() -> Option<std::path::PathBuf> {
    rfd::FileDialog::new()
        .add_filter("Clickteam EXE", &["exe"])
        .add_filter("CCN / GAM", &["ccn", "gam"])
        .add_filter("All Files", &["*"])
        .set_title("Select a Clickteam Fusion game")
        .pick_file()
}

fn pick_folder() -> Option<std::path::PathBuf> {
    rfd::FileDialog::new()
        .set_title("Select output folder for images")
        .pick_folder()
}
