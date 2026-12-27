//! Small, optional SD detail pass. Keep the unmodified luma of one scanline,
//! so in-place updates never propagate into the next pixel or the next row.
#[derive(Default)]
pub struct Clarity {
    above: Vec<i16>,
}
fn luma(pixel: &[u8]) -> i16 {
    (i16::from(pixel[0]) * 3 + i16::from(pixel[1]) * 6 + i16::from(pixel[2])) / 10
}
impl Clarity {
    pub fn apply(&mut self, rgba: &mut [u8], width: usize) {
        if width < 3 || rgba.len() < width * 12 {
            return;
        }
        let stride = 4 * width;
        self.above.clear();
        self.above.extend(rgba[..stride].chunks_exact(4).map(luma));
        let mut rest = &mut rgba[stride..];
        while rest.len() >= stride * 2 {
            let (line, below) = rest.split_at_mut(stride);
            let mut left = luma(line);
            for (x, up) in self.above.iter_mut().enumerate().take(width - 1).skip(1) {
                let i = x * 4;
                let center = luma(&line[i..]);
                let right = luma(&line[i + 4..]);
                let down = luma(&below[i..]);
                let diff = center * 4 - left - right - *up - down;
                // Keep noise, ringing at high contrast edges and clipped colours
                // out of the boost. Use a single delta to preserve chroma.
                if (16..=192).contains(&diff.abs()) {
                    let rgb = &mut line[i..i + 3];
                    let delta = (diff / 16).clamp(-6, 6);
                    if rgb
                        .iter()
                        .all(|&c| (0..=255).contains(&(i16::from(c) + delta)))
                    {
                        for value in rgb {
                            *value = (i16::from(*value) + delta) as u8;
                        }
                    }
                }
                left = center;
                *up = center;
            }
            rest = below;
        }
    }
}
#[cfg(test)]
#[path = "../tests/unit/clarity.rs"]
mod tests;
