//! Android TV preset thresholds and two fixed-size probes from web/device-quality.mjs.
pub const TIMEOUTS: [u8; 9] = [5, 10, 12, 15, 20, 30, 40, 60, 90];
pub fn preset(memory: u64, cores: usize, millis: f64) -> u8 {
    if millis > 0. && millis <= 12. && memory >= 4 && cores >= 6 {
        0
    } else if millis > 0. && millis <= 24. && memory >= 2 && cores >= 4 {
        1
    } else {
        2
    }
}
#[cfg(not(target_os = "android"))]
thread_local! {pub static TEST_PRESET: std::cell::Cell<u8> =const {std::cell::Cell::new(2)};}
#[cfg(not(target_os = "android"))]
pub fn automatic() -> u8 {
    TEST_PRESET.get()
}
#[cfg(target_os = "android")]
pub fn automatic() -> u8 {
    use std::{sync::OnceLock, time::Instant};
    static LEVEL: OnceLock<u8> = OnceLock::new();
    *LEVEL.get_or_init(|| {
        let pages = unsafe { libc::sysconf(libc::_SC_PHYS_PAGES) }.max(0) as u64;
        let size = unsafe { libc::sysconf(libc::_SC_PAGESIZE) }.max(0) as u64;
        let cores = std::thread::available_parallelism().map_or(0, usize::from);
        let sample = || {
            let time = Instant::now();
            let mut x = 7u64;
            let mut values = (0..20000)
                .map(|_| {
                    x = x * 16807 % 2147483647;
                    x
                })
                .collect::<Vec<_>>();
            values.sort_unstable();
            let mut names = values[..3000]
                .iter()
                .map(|n| format!("Titre {n:x}"))
                .collect::<Vec<_>>();
            names.sort_unstable();
            std::hint::black_box(&names);
            time.elapsed().as_secs_f64() * 1000.
        };
        preset(
            pages.saturating_mul(size) >> 30,
            cores,
            sample().min(sample()),
        )
    })
}
#[cfg(test)]
mod tests {
    #[test]
    fn tv_graphics_choose_the_same_boundaries_as_device_quality() {
        for (memory, cpus, ms, level) in [
            (4, 6, 12., 0),
            (4, 6, 12.1, 1),
            (2, 4, 24., 1),
            (8, 8, 24.1, 2),
            (0, 8, 5., 2),
            (8, 8, 0., 2),
        ] {
            assert_eq!(super::preset(memory, cpus, ms), level)
        }
    }
}
