#[cfg(any(test, target_os = "android"))]
const PRODUCT_VERSION: &str = concat!(
    "Vibe Player ",
    env!("CARGO_PKG_VERSION"),
    " · build ",
    env!("ANDROID_VERSION_CODE")
);

#[cfg(any(test, target_os = "android"))]
mod backup;
#[cfg(any(test, target_os = "android"))]
mod browse;
#[cfg(any(test, target_os = "android"))]
mod browse_grid;
#[cfg(any(test, target_os = "android"))]
mod cache;
#[cfg(any(test, target_os = "android"))]
mod cadence;
#[cfg(any(test, target_os = "android"))]
mod dock;
#[cfg(any(test, target_os = "android"))]
mod epg;
#[cfg(any(test, target_os = "android"))]
mod film;
#[cfg(any(test, target_os = "android"))]
mod house;
#[cfg(any(test, target_os = "android"))]
mod import;
#[cfg(any(test, target_os = "android"))]
mod ink;
#[cfg(target_os = "android")]
mod keystore;
#[cfg(any(test, target_os = "android"))]
mod locale;
#[cfg(any(test, target_os = "android"))]
mod multiple;
#[cfg(any(test, target_os = "android"))]
mod network;
#[cfg(target_os = "android")]
mod platform;
#[cfg(any(test, target_os = "android"))]
mod preview;
#[cfg(any(test, target_os = "android"))]
mod quality;
#[cfg(any(test, target_os = "android"))]
mod remote;
#[cfg(any(test, target_os = "android"))]
mod scene;
#[cfg(any(test, target_os = "android"))]
mod shelves;
#[cfg(any(test, target_os = "android"))]
mod storage;
#[cfg(any(test, target_os = "android"))]
mod tracks;
#[cfg(any(test, target_os = "android"))]
mod versions;
#[cfg(target_os = "android")]
mod vlc;

#[cfg(any(test,target_os="android"))]
#[path = "../../playback/vibe.rs"]
mod video_vibe;
