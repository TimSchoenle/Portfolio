//! The site's raster icons and its `favicon.ico`, rasterized from the site's own `favicon.svg`.
//!
//! Browsers install a site as an app only when its manifest lists a 192 × 192 and a 512 × 512
//! raster icon; an SVG alone does not qualify. Rendering them here, from the same SVG the page
//! uses, keeps them a function of that file instead of two committed copies that drift from it.

use portfolio_data::APP_ICONS;

use crate::world::{Asset, render_png};

/// The favicon, the one source every icon is drawn from.
const FAVICON: &[u8] = include_bytes!("../../web/assets/favicon.svg");

/// The name the favicon is registered under in the Typst world.
const FAVICON_NAME: &str = "favicon.svg";

/// The site background, copied from `--bg` in `apps/web/assets/input.css`.
///
/// It matches the manifest's `background_color`, so the splash screen and the icon share one
/// colour.
const BACKGROUND: &str = "#0a0d14";

/// Renders every icon in [`APP_ICONS`] as `(file name, PNG bytes)`.
///
/// # Errors
///
/// Returns a description of the first icon that failed to compile or encode.
pub(crate) fn render_all() -> Result<Vec<(&'static str, Vec<u8>)>, String> {
    let assets = [Asset {
        name: FAVICON_NAME.to_owned(),
        bytes: typst::foundations::Bytes::new(FAVICON),
    }];
    APP_ICONS
        .iter()
        .map(|&(size, name)| {
            // One point per pixel, so the page size in points is the icon size in pixels.
            render_png(markup(size), 1.0, &assets)
                .map(|png| (name, png))
                .map_err(|err| format!("{name}: {err}"))
        })
        .collect()
}

/// The edge length of the PNG inside `favicon.ico`, in pixels.
///
/// One size is enough: browsers scale it for the tab, and 48 pixels stays sharp at the 2x tab size.
const ICO_SIZE: u32 = 48;

/// Renders `favicon.ico`: a single-image ICO file holding a PNG of the favicon.
///
/// # Errors
///
/// Returns a description of the failure when the image does not compile or encode.
pub(crate) fn render_favicon_ico() -> Result<Vec<u8>, String> {
    let assets = [Asset {
        name: FAVICON_NAME.to_owned(),
        bytes: typst::foundations::Bytes::new(FAVICON),
    }];
    let png =
        render_png(markup(ICO_SIZE), 1.0, &assets).map_err(|err| format!("favicon.ico: {err}"))?;
    ico_wrapping(&png, ICO_SIZE)
}

/// The bytes of an ICO file's header and its one directory entry, which come before the image.
const ICO_IMAGE_OFFSET: u32 = 6 + 16;

/// Wraps one `size`-pixel PNG into an ICO file, the format every browser has read PNG entries
/// from since Windows Vista.
///
/// # Errors
///
/// Returns an error when `size` does not fit the format's one-byte edge length or the PNG is too
/// large for its four-byte length field.
fn ico_wrapping(png: &[u8], size: u32) -> Result<Vec<u8>, String> {
    // The directory stores an edge length of 256 as 0.
    let edge = match size {
        256 => 0,
        _ => u8::try_from(size)
            .map_err(|_| format!("an ICO image is at most 256 pixels, not {size}"))?,
    };
    let length =
        u32::try_from(png.len()).map_err(|_| "the PNG is too large for an ICO entry".to_owned())?;
    let mut ico = Vec::with_capacity(png.len() + 22);
    ico.extend_from_slice(&0u16.to_le_bytes()); // reserved
    ico.extend_from_slice(&1u16.to_le_bytes()); // type: icon
    ico.extend_from_slice(&1u16.to_le_bytes()); // image count
    ico.extend_from_slice(&[edge, edge, 0, 0]); // width, height, palette size, reserved
    ico.extend_from_slice(&1u16.to_le_bytes()); // colour planes
    ico.extend_from_slice(&32u16.to_le_bytes()); // bits per pixel
    ico.extend_from_slice(&length.to_le_bytes());
    ico.extend_from_slice(&ICO_IMAGE_OFFSET.to_le_bytes());
    ico.extend_from_slice(png);
    Ok(ico)
}

/// Builds the Typst markup for one icon: a square page of `size` points with the mark centred.
// The 70% inset keeps the mark inside the circle a launcher may crop the icon to.
fn markup(size: u32) -> String {
    format!(
        "#set page(width: {size}pt, height: {size}pt, margin: 0pt, fill: rgb(\"{BACKGROUND}\"))\n\
         #align(center + horizon, image(\"{FAVICON_NAME}\", width: 70%))\n"
    )
}

#[cfg(test)]
mod tests {
    use super::{ICO_SIZE, ico_wrapping, render_all, render_favicon_ico};
    use portfolio_data::APP_ICONS;

    /// Reads the width and height from a PNG header, big-endian at bytes 16..24.
    fn dimensions(png: &[u8]) -> (u32, u32) {
        let word = |at: usize| u32::from_be_bytes(png[at..at + 4].try_into().unwrap());
        (word(16), word(20))
    }

    #[test]
    fn the_ico_holds_one_png_at_its_declared_size() {
        let ico = render_favicon_ico().expect("the favicon renders");
        assert_eq!(
            &ico[..6],
            &[0, 0, 1, 0, 1, 0],
            "reserved, icon type, one image"
        );
        let edge = u8::try_from(ICO_SIZE).unwrap();
        assert_eq!(&ico[6..8], &[edge, edge]);
        let length = u32::from_le_bytes(ico[14..18].try_into().unwrap()) as usize;
        let offset = u32::from_le_bytes(ico[18..22].try_into().unwrap()) as usize;
        assert_eq!(offset, 22);
        assert_eq!(ico.len(), offset + length);
        let png = &ico[offset..];
        assert_eq!(&png[1..4], b"PNG");
        assert_eq!(dimensions(png), (ICO_SIZE, ICO_SIZE));
    }

    #[test]
    fn the_ico_directory_writes_256_as_zero_and_refuses_larger() {
        assert_eq!(ico_wrapping(b"x", 256).unwrap()[6..8], [0, 0]);
        assert!(ico_wrapping(b"x", 257).is_err());
    }

    #[test]
    fn every_icon_renders_at_its_declared_size() {
        let icons = render_all().expect("the icons render");
        assert_eq!(icons.len(), APP_ICONS.len());
        for ((name, png), (size, expected)) in icons.iter().zip(APP_ICONS) {
            assert_eq!(*name, expected);
            assert_eq!(dimensions(png), (size, size), "{name}");
        }
    }
}
