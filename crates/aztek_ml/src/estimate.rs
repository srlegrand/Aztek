//! How much memory a run needs, worked out before it starts from the model's files and the run's settings, so that a
//! run too large for the machine is refused with both numbers instead of being started and ended by the system.
//!
//! The numbers are fitted to runs measured on the processor on 14/12/2026, with the model kept loaded between runs as
//! the worker keeps it (docs/MANTIS.md has the table), and lean a little to the high side: a run refused can be
//! forced, a run the system ends cannot be taken back. What is counted is the memory a run holds that cannot be given
//! back while it goes. The model's file is read in place and what is held of it is given back when memory is wanted,
//! so it does not count.

use crate::{image_gen, inspect};
use std::path::Path;

const MB: u64 = 1024 * 1024;

/// A part's weights as the run holds them: 32 bit numbers, whatever the file stores them as.
fn numbers(weights: &Path) -> u64 {
    let file = std::fs::metadata(weights).map(|m| m.len()).unwrap_or(0);
    inspect::parameters_of(weights).unwrap_or(file / 4) * 4
}

/// What a text run holds at its most: the weights, and room to work in. Measured: a model of 135 million numbers
/// held 552 MB, 39 MB over its weights.
pub fn text(dir: &Path) -> u64 {
    numbers(&dir.join("model.safetensors")) + 256 * MB
}

/// What a picture run holds at its most. The largest part, the network that takes the noise out, is held from the
/// start of a run to its end, since the worker keeps it for the next picture. Over it comes the most of three things
/// that are held one after the other: the prompt's reader; what the steps work in; the part that turns the result
/// into pixels with what that works in.
///
/// What the steps work in grows with the square of the picture's area: the attention sets every 8 by 8 pixel cell
/// against every other, for each of 8 heads, and following the prompt (a guidance over 1) takes two pictures through
/// at once. Measured with the 1.5 model: 76 bytes for each pair of cells and each pass. What the last part works in
/// grows with the area: 7680 bytes a pixel covers the sizes measured (256 to 512 pixels a side gave 5800 to 7200).
/// Up to about 448 pixels a side the last part is the most a run holds; over that, the steps are.
pub fn image(dir: &Path, width: usize, height: usize, guided: bool) -> u64 {
    let part = |name: &str| image_gen::part_weights(dir, name).map_or(0, |w| numbers(&w));
    let (width, height) = (image_gen::rounded(width) as u64, image_gen::rounded(height) as u64);
    let cells = (width / 8) * (height / 8);
    let passes = if guided { 2 } else { 1 };
    let steps = cells * cells * 76 * passes;
    let pixels = part("vae") + width * height * 7680;
    part("unet") + steps.max(part("text_encoder")).max(pixels) + 300 * MB
}

/// A size for people, as the messages about memory say it: 512 MB, 3.4 GB.
pub fn said(bytes: u64) -> String {
    if bytes >= 1000 * MB {
        format!("{:.1} GB", bytes as f64 / (1024.0 * MB as f64))
    } else {
        format!("{} MB", bytes.div_ceil(MB))
    }
}
