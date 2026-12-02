//! Wayland reads the icon from the `.desktop` entry `make launcher` installs, never the
//! window, so there the window icon is a no-op.

use winit::window::{Icon, Window};

/// The window icon: winit hands it to X11's `_NET_WM_ICON`.
const WINDOW_ICON_PNG: &[u8] = include_bytes!("../../../../engine/icon/rusty-256.png");

/// Give `window` the rusty logo.
pub fn apply(window: &Window) {
    window.set_window_icon(window_icon());
}

fn window_icon() -> Option<Icon> {
    let rgba = decode(WINDOW_ICON_PNG)?;
    let (width, height) = rgba.dimensions();
    Icon::from_rgba(rgba.into_raw(), width, height).ok()
}

/// Decode an embedded PNG to RGBA; `None` only if the embedded bytes are corrupt.
fn decode(png: &[u8]) -> Option<image::RgbaImage> {
    image::load_from_memory_with_format(png, image::ImageFormat::Png)
        .ok()
        .map(|img| img.into_rgba8())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_embedded_icon_decodes_to_its_size() {
        let rgba = decode(WINDOW_ICON_PNG).expect("the embedded icon is a valid PNG");
        assert_eq!(rgba.dimensions(), (256, 256));
    }

    #[test]
    fn the_window_icon_builds() {
        assert!(window_icon().is_some());
    }
}
