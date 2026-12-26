#[cfg(any(test, target_os = "android"))]
mod backup;
#[cfg(any(test, target_os = "android"))]
mod browse;
#[cfg(any(test, target_os = "android"))]
mod cache;
#[cfg(any(test, target_os = "android"))]
mod dock;
#[cfg(any(test, target_os = "android"))]
mod house;
#[cfg(target_os = "android")]
mod keystore;
#[cfg(target_os = "android")]
mod platform;
#[cfg(any(test, target_os = "android"))]
mod scene;
#[cfg(target_os = "android")]
mod vlc;
