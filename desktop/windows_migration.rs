//! Companion for the one-time Windows 0.9.x update. The installed updater
//! requires resources/app.asar and resources/DockUpdate.exe. Ship native
//! support for the user and its offline help instead of the Electron runtime.
//! No network requests, profile access or changes to the installation.
#![cfg_attr(windows, windows_subsystem = "windows")]

use std::io;

const GUIDE: &str = "Vous utilisez maintenant Vibe Player. Pour lire vos vidéos, installez VLC 3 en 64 bits.\r\n\r\nReconnectez votre source depuis un profil adulte. Dans « Sauvegarde et transfert », indiquez le fichier JSON exporté depuis Dock IPTV. Choisissez « Prévisualiser », associez les catalogues, puis « Importer dans de nouveaux profils ». L’ancien profil reste sur le PC.\r\n\r\nOuvrir la page officielle des mises à jour de Vibe Player ?";
const VERSION: &str = include_str!("../deploy/rust/windows-version.json");

// ASAR uses two little-endian Chromium pickles, followed by the raw files.
// Both payloads are fixed at build time. Match them byte for byte before
// displaying the help. No untrusted filenames or links are interpreted.
fn resources() -> Vec<u8> {
    let json = format!(
        r#"{{"files":{{"guide.txt":{{"size":{},"offset":"0"}},"version.json":{{"size":{},"offset":"{}"}}}}}}"#,
        GUIDE.len(),
        VERSION.len(),
        GUIDE.len()
    );
    let padded = json.len().next_multiple_of(4);
    let mut bytes = vec![];
    for length in [4, padded + 8, padded + 4, json.len()] {
        bytes.extend_from_slice(&(length as u32).to_le_bytes());
    }
    bytes.extend_from_slice(json.as_bytes());
    bytes.resize(16 + padded, 0);
    bytes.extend_from_slice(GUIDE.as_bytes());
    bytes.extend_from_slice(VERSION.as_bytes());
    bytes
}

#[cfg(any(windows, test))]
fn read_guide(bytes: &[u8]) -> io::Result<&str> {
    if bytes != resources() {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let end = bytes.len() - VERSION.len();
    Ok(std::str::from_utf8(&bytes[end - GUIDE.len()..end]).unwrap())
}

#[cfg(windows)]
fn show(text: &str) -> io::Result<()> {
    use std::ptr::null;
    #[link(name = "user32")]
    extern "system" {
        fn MessageBoxW(owner: usize, text: *const u16, title: *const u16, flags: u32) -> i32;
    }
    #[link(name = "shell32")]
    extern "system" {
        fn ShellExecuteW(
            owner: usize,
            op: *const u16,
            file: *const u16,
            args: *const u16,
            dir: *const u16,
            how: i32,
        ) -> isize;
    }
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<_>>();
    let title = wide("Vibe Player · Migration et mises à jour");
    let prompt = wide(text);
    // Yes / No, information icon, No selected by default.
    match unsafe { MessageBoxW(0, prompt.as_ptr(), title.as_ptr(), 0x144) } {
        0 => Err(io::Error::last_os_error()),
        6 => {
            let url = wide("https://flux.estrasse.fr/");
            let result = unsafe { ShellExecuteW(0, null(), url.as_ptr(), null(), null(), 1) };
            if result <= 32 {
                return Err(io::Error::other("Ouverture du site impossible."));
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

#[cfg(windows)]
fn main() -> io::Result<()> {
    use std::io::Read;
    let input = std::env::current_exe()?.with_file_name("app.asar");
    let mut bytes = Vec::new();
    std::fs::File::open(input)?
        .take(16384)
        .read_to_end(&mut bytes)?;
    let guide = read_guide(&bytes)?;
    match std::env::args_os().nth(1) {
        None => show(guide),
        Some(arg) if arg == "--verify" => Ok(()),
        _ => Err(io::ErrorKind::InvalidInput.into()),
    }
}

#[cfg(not(windows))]
fn main() -> io::Result<()> {
    use std::io::Write;
    std::io::stdout().write_all(&resources())
}

#[test]
fn rejects_partial_or_changed_help() {
    let mut content = resources();
    assert_eq!(read_guide(&content).unwrap(), GUIDE);
    assert!(read_guide(&content[..content.len() - 1]).is_err());
    content[22] ^= 1;
    assert!(read_guide(&content).is_err());
}
