use std::{fs, path::Path};

fn ensure_windows_icon() {
    let icon_dir = Path::new("icons");
    let icon_path = icon_dir.join("icon.ico");

    if icon_path.exists() {
        return;
    }

    // A tiny valid 1x1, 32-bit ICO keeps Windows resource compilation
    // deterministic until the final Cadeo-branded artwork is added.
    // The icon is generated at build time and is not committed as a binary.
    let mut ico = Vec::with_capacity(70);
    ico.extend_from_slice(&[0, 0, 1, 0, 1, 0]); // ICONDIR
    ico.extend_from_slice(&[1, 1, 0, 0, 1, 0, 32, 0]); // ICONDIRENTRY
    ico.extend_from_slice(&[48, 0, 0, 0]); // image size
    ico.extend_from_slice(&[22, 0, 0, 0]); // image offset
    ico.extend_from_slice(&[40, 0, 0, 0]); // BITMAPINFOHEADER size
    ico.extend_from_slice(&[1, 0, 0, 0]); // width
    ico.extend_from_slice(&[2, 0, 0, 0]); // doubled height (XOR + AND)
    ico.extend_from_slice(&[1, 0, 32, 0]); // planes, bit depth
    ico.extend_from_slice(&[0, 0, 0, 0]); // BI_RGB
    ico.extend_from_slice(&[4, 0, 0, 0]); // image data size
    ico.extend_from_slice(&[0; 16]); // resolution and palette fields
    ico.extend_from_slice(&[36, 91, 190, 255]); // BGRA pixel
    ico.extend_from_slice(&[0, 0, 0, 0]); // AND mask row

    fs::create_dir_all(icon_dir).expect("create Tauri icon directory");
    fs::write(icon_path, ico).expect("write temporary Windows ICO resource");
}

fn main() {
    ensure_windows_icon();
    tauri_build::build();
}
