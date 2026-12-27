//! Pixel comparison of native screenshots rendered with the same fixture.
//! No masks, rescaling, translation or timestamp normalization.
use std::io;
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let mut rows = Vec::new();
    while let Some(left) = args.next() {
        let right = args.next().ok_or("Missing second screenshot")?;
        let a = image::open(&left)?.to_rgb8();
        let b = image::open(&right)?.to_rgb8();
        let [w, h] = [a.width(), a.height()];
        if a.dimensions() != b.dimensions() {
            return Err(format!("Dimensions differ {left} {right}").into());
        }
        let mut sum = 0u64;
        let mut error = 0u64;
        let mut same = 0u64;
        let mut changed = 0u64;
        // In addition to whole-screen metrics, measure the entire bottom
        // quarter to detect a changed dock even against a matching backdrop.
        let mut bottom_sum = 0u64;
        let first_row = 3 * h / 4;
        for (i, (x, y)) in a.pixels().zip(b.pixels()).enumerate() {
            let mut max = 0;
            for k in 0..3 {
                let d = u64::from(x[k].abs_diff(y[k]));
                sum += d;
                if i >= first_row as usize * w as usize {
                    bottom_sum += d;
                }
                max = max.max(d);
                error += d * d;
            }
            if max == 0 {
                same += 1
            }
            if max > 32 {
                changed += 1
            }
        }
        let count = u64::from(w) * u64::from(h);
        let n = (count * 3) as f64;
        let name = |s: &str| {
            std::path::Path::new(s)
                .file_name()
                .unwrap()
                .to_string_lossy()
                .to_string()
        };
        rows.push(serde_json::json!({"reference":name(&left),"rust":name(&right),"width":w,"height":h,"pixels":count,"identical":same,"any_channel_delta_over_32":changed,"rgb_mae":sum as f64/n,"rgb_rmse":(error as f64/n).sqrt(),"bottom_quarter_mae":bottom_sum as f64/(3.*w as f64*(h-first_row) as f64)}));
    }
    serde_json::to_writer_pretty(io::stdout(), &rows)?;
    Ok(())
}
