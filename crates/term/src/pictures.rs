//! Pictures that programs send with the protocol of the kitty terminal.

use std::sync::Arc;

use ghostty_vt::kitty::graphics::{Graphics, ImageFormat, RustPngDecoder, set_png_decoder};
use ghostty_vt::render::{ImageIterator, ImageLayer, ImagePlacement, Snapshot};
use ghostty_vt::{Error, Terminal};
use grid::{Image, Layer, Picture};

/// What the pictures of one session may take, in bytes. One that fills a 4K
/// screen has 33 million.
const ROOM: u64 = 100_000_000;

/// Stands in the text where a program lets a picture show through.
pub const PLACEHOLDER: char = '\u{10EEEE}';

/// Lets an engine keep pictures, on the thread that feeds it.
///
/// # Errors
///
/// When the engine has no memory left.
pub fn keep_pictures(terminal: &mut Terminal) -> Result<(), Error> {
    set_png_decoder(Some(Box::new(RustPngDecoder::new())))?;
    terminal.set_kitty_image_storage_limit(ROOM)?;
    // Windows keeps a screen of its own beside ours, and that one takes no lines
    // back when it grows.
    #[cfg(windows)]
    terminal.set_resize_pull_scrollback(false)?;
    Ok(())
}

/// Reads the pictures of one engine.
pub struct PictureReader(ImageIterator);

impl PictureReader {
    /// Prepares an engine, on the thread that feeds it.
    ///
    /// # Errors
    ///
    /// When the engine has no memory left.
    pub fn new(terminal: &mut Terminal) -> Result<Self, Error> {
        keep_pictures(terminal)?;
        Ok(Self(ImageIterator::new()?))
    }

    /// The visible pictures, the lowest first. Images among `last` are used
    /// again. One that can't be read is left out: an error here would end the
    /// session, and no picture is worth that.
    pub fn read(
        &mut self,
        terminal: &Terminal,
        snapshot: &Snapshot<'_>,
        last: &[Picture],
    ) -> Vec<Picture> {
        self.all(terminal, snapshot, last).unwrap_or_default()
    }

    fn all(
        &mut self,
        terminal: &Terminal,
        snapshot: &Snapshot<'_>,
        last: &[Picture],
    ) -> Result<Vec<Picture>, Error> {
        let cell_px = (
            terminal.width_px()? / u32::from(terminal.cols()?),
            terminal.height_px()? / u32::from(terminal.rows()?),
        );
        // Nobody has said yet how big a cell is.
        if cell_px.0 == 0 || cell_px.1 == 0 {
            return Ok(Vec::new());
        }
        let graphics = terminal.kitty_graphics()?;
        let mut found = Vec::new();
        let mut places = self.0.update(snapshot)?;
        while let Some(place) = places.next() {
            let Ok(place) = place else { continue };
            let known = last
                .iter()
                .map(|picture| &picture.image)
                .chain(
                    found
                        .iter()
                        .map(|(_, picture): &(_, Picture)| &picture.image),
                )
                .find(|image| image.serial == place.image_generation)
                .map(Arc::clone);
            let Some(image) = known.or_else(|| image(&graphics, &place).map(Arc::new)) else {
                continue;
            };
            let picture = Picture {
                image,
                layer: match place.layer {
                    ImageLayer::BelowBackground => Layer::UnderGrounds,
                    ImageLayer::BelowText => Layer::UnderText,
                    ImageLayer::AboveText => Layer::OverText,
                },
                cell: place.viewport_col,
                row: place.viewport_row,
                offset: (place.cell_offset_x, place.cell_offset_y),
                size: (place.pixel_width, place.pixel_height),
                cell_px,
                part: [
                    place.source_x,
                    place.source_y,
                    place.source_width,
                    place.source_height,
                ],
            };
            let height = (picture.layer, place.z, place.image_id, place.placement_id);
            found.push((height, picture));
        }
        found.sort_by_key(|(height, _)| *height);
        Ok(found.into_iter().map(|(_, picture)| picture).collect())
    }
}

/// The pixels of a picture, if the engine has all of them.
fn image(graphics: &Graphics<'_>, place: &ImagePlacement) -> Option<Image> {
    let image = graphics.image(place.image_id)?;
    let (width, height) = (image.width().ok()?, image.height().ok()?);
    let data = image.data().ok()?;
    let pixels: Vec<u8> = match image.format().ok()? {
        ImageFormat::Rgba => data.to_vec(),
        ImageFormat::Rgb => each(data, |[red, green, blue]| [red, green, blue, 255]),
        ImageFormat::GrayAlpha => each(data, |[grey, strength]| [grey, grey, grey, strength]),
        ImageFormat::Gray => each(data, |[grey]| [grey, grey, grey, 255]),
        _ => return None,
    };
    let whole = u64::from(width) * u64::from(height) * 4;
    (whole > 0 && u64::try_from(pixels.len()) == Ok(whole)).then_some(Image {
        serial: place.image_generation,
        width,
        height,
        pixels,
    })
}

fn each<const N: usize>(data: &[u8], pixel: impl Fn([u8; N]) -> [u8; 4]) -> Vec<u8> {
    data.as_chunks()
        .0
        .iter()
        .flat_map(|part| pixel(*part))
        .collect()
}
