//! The publisher signs the version, platform and both file digests. Nothing
//! from the ZIP controls a path, command line or installation directory.
use super::*;
use base64::{engine::general_purpose::STANDARD, Engine};
use ring::{digest, signature};
use std::io::{self, Seek, Write};
use std::path::{Path, PathBuf};
use std::sync::{
    atomic::{AtomicBool, AtomicU64, Ordering},
    Arc,
};
use tempfile::{TempDir, TempPath};

const KEY: &[u8; 32] = include_bytes!("distribution.pub");
const EXE: &str = "Dock-IPTV-Windows-x64.exe";
const MAX: u64 = 384 * 1024 * 1024;
type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;

#[derive(serde::Deserialize)]
struct Offer {
    channel: String,
    version: String,
    build: u64,
    windows: Payload,
}
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Payload {
    size: u64,
    sha256: String,
    exe_size: u64,
    exe_sha256: String,
    signature: String,
}
impl Offer {
    fn message(&self) -> String {
        let w = &self.windows;
        format!(
            "Dock Player Rust Windows x64\n{}\n{}\n{}\n{}\n{}\n{}\n",
            self.version, self.build, w.size, w.sha256, w.exe_size, w.exe_sha256
        )
    }
    fn verify(&self, key: &[u8], expected: [u64; 4]) -> Result<()> {
        let [a, b, c, build] = expected;
        let w = &self.windows;
        let hash = |h: &str| {
            h.len() == 64
                && h.bytes()
                    .all(|v| v.is_ascii_hexdigit() && !v.is_ascii_uppercase())
        };
        if self.channel != "rust"
            || self.version != format!("{a}.{b}.{c}")
            || self.build != build
            || !(1..=MAX).contains(&w.size)
            || !(1..=MAX).contains(&w.exe_size)
            || !hash(&w.sha256)
            || !hash(&w.exe_sha256)
        {
            return Err("invalid offer".into());
        }
        signature::UnparsedPublicKey::new(&signature::ED25519, key)
            .verify(self.message().as_bytes(), &STANDARD.decode(&w.signature)?)
            .map_err(|_| "invalid signature".into())
    }
}

#[cfg(any(windows, test))]
pub(super) fn authentic(bytes: &[u8], id: [u64; 4]) -> bool {
    serde_json::from_slice::<Offer>(bytes).is_ok_and(|offer| offer.verify(KEY, id).is_ok())
}

#[derive(Default, Clone)]
pub(super) struct Progress {
    bytes: Arc<AtomicU64>,
    size: Arc<AtomicU64>,
    cancel: Arc<AtomicBool>,
}
impl Progress {
    pub(super) fn cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed)
    }
    pub(super) fn fraction(&self) -> f32 {
        self.bytes.load(Ordering::Relaxed) as f32 / self.size.load(Ordering::Relaxed).max(1) as f32
    }
    fn copy(
        &self,
        mut src: impl Read,
        mut dst: impl Write,
        size: u64,
        sha: &str,
        network: bool,
    ) -> Result<()> {
        let mut digest = digest::Context::new(&digest::SHA256);
        let mut buf = [0; 64 * 1024];
        let mut sum = 0u64;
        loop {
            if self.cancel.load(Ordering::Relaxed) {
                return Err("cancelled".into());
            }
            let n = src.read(&mut buf)?;
            if n == 0 {
                break;
            }
            sum += n as u64;
            if sum > size {
                return Err("size".into());
            }
            dst.write_all(&buf[..n])?;
            digest.update(&buf[..n]);
            if network {
                self.bytes.store(sum, Ordering::Relaxed);
            }
        }
        let hash = digest
            .finish()
            .as_ref()
            .iter()
            .map(|n| format!("{n:02x}"))
            .collect::<String>();
        if sum != size || hash != sha {
            return Err("digest".into());
        }
        Ok(())
    }
    fn extract(&self, input: impl Read, dir: &Path, w: &Payload) -> Result<Ready> {
        let mut archive = tempfile::tempfile_in(dir)?;
        self.size.store(w.size, Ordering::Relaxed);
        self.copy(input, &mut archive, w.size, &w.sha256, true)?;
        archive.rewind()?;
        let mut zip = zip::ZipArchive::new(archive)?;
        if zip.file_names().filter(|name| *name == EXE).count() != 1 {
            return Err("missing executable".into());
        }
        let mut entry = zip.by_name(EXE)?;
        if entry.name() != EXE || !entry.is_file() || entry.size() != w.exe_size {
            return Err("member".into());
        }
        let mut staged = tempfile::Builder::new()
            .prefix("DockPlayer-")
            .suffix(".tmp")
            .tempfile_in(dir)?;
        self.copy(&mut entry, &mut staged, w.exe_size, &w.exe_sha256, false)?;
        staged.as_file().sync_all()?;
        Ok(Ready {
            file: staged.into_temp_path(),
            size: w.exe_size,
            sha: w.exe_sha256.clone(),
        })
    }
    #[cfg(windows)]
    fn fetch(&self, expected: [u64; 4], dir: &Path) -> Result<Ready> {
        let offer: Offer = serde_json::from_slice(&manifest()?)?;
        offer.verify(KEY, expected)?;
        let url = format!(
            "https://flux.estrasse.fr/telechargements/rust-{}/Dock-Player-Windows-x64.zip",
            offer.version
        );
        let response = reqwest::blocking::Client::builder()
            .https_only(true)
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(8))
            .timeout(Duration::from_secs(300))
            .build()?
            .get(&url)
            .send()?;
        if response.status() != reqwest::StatusCode::OK
            || response.url().as_str() != url
            || response
                .content_length()
                .is_some_and(|s| s != offer.windows.size)
        {
            return Err("download".into());
        }
        self.extract(response, dir, &offer.windows)
    }
    #[cfg(windows)]
    pub(super) fn download(&self, id: [u64; 4]) -> std::result::Result<Ready, String> {
        let target = std::env::current_exe().map_err(|_| "exe")?;
        if id <= current() {
            return Err("old".into());
        }
        self.fetch(id, target.parent().ok_or("dir")?)
            .map_err(|_| "update".into())
    }
}

pub(super) struct Ready {
    file: TempPath,
    size: u64,
    sha: String,
}
pub(super) struct Installed {
    exe: PathBuf,
    backup: TempDir,
}

impl Ready {
    fn verify(&self) -> Result<()> {
        if !self.file.symlink_metadata()?.file_type().is_file() {
            return Err("file".into());
        }
        Progress::default().copy(
            std::fs::File::open(&self.file)?,
            io::sink(),
            self.size,
            &self.sha,
            false,
        )
    }
    // Move the running image aside on the same volume. A sharing violation
    // leaves it in place. Do not copy or execute anything on that failure.
    fn swap(self, exe: PathBuf) -> Result<Installed> {
        self.verify()?;
        let backup = tempfile::Builder::new()
            .prefix("DockPlayer-")
            .tempdir_in(exe.parent().ok_or("path")?)?;
        let previous = backup.path().join("previous.exe");
        std::fs::rename(&exe, &previous)?;
        if self.file.persist_noclobber(&exe).is_err() {
            if std::fs::rename(previous, &exe).is_err() {
                let _ = backup.keep();
            }
            return Err("replace".into());
        }
        Ok(Installed { exe, backup })
    }
    #[cfg(windows)]
    pub(super) fn install(self) -> Result<Installed> {
        self.swap(std::env::current_exe()?)
    }
}
impl Installed {
    fn rollback(self) -> Result<()> {
        let old = self.backup.path().join("previous.exe");
        if let Err(e) = std::fs::rename(old, &self.exe) {
            let _ = self.backup.keep();
            return Err(e.into());
        }
        Ok(())
    }
    #[cfg(windows)]
    pub(super) fn restart(self) {
        let run = |path: &Path| std::process::Command::new(path).spawn();
        if run(&self.exe).is_err() {
            let exe = self.exe.clone();
            if self.rollback().is_ok() {
                let _ = run(&exe);
            }
        }
    }
}

// Exercise the signed download and the swap against a disposable file only.
#[cfg(windows)]
pub(crate) fn verify_package() -> bool {
    fn run() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let staged = Progress::default().fetch(current(), dir.path())?;
        let path = dir.path().join("Dock Player.exe");
        // The target has its own running process, just like a real update.
        let original = std::env::current_exe()?;
        std::fs::copy(&original, &path)?;
        let mut player = std::process::Command::new(&path)
            .arg("--verify-playback")
            .spawn()?;
        let installed = staged.swap(path.clone());
        let status = player.wait()?;
        let installed = installed?;
        if !status.success()
            || !std::process::Command::new(&path)
                .arg("--verify-tracks")
                .status()?
                .success()
        {
            return Err("launch".into());
        }
        installed.rollback()?;
        if std::fs::metadata(path)?.len() != std::fs::metadata(original)?.len() {
            return Err("recovery".into());
        }
        Ok(())
    }
    run().is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ring::signature::KeyPair;

    fn sha(bytes: &[u8]) -> String {
        digest::digest(&digest::SHA256, bytes)
            .as_ref()
            .iter()
            .map(|n| format!("{n:02x}"))
            .collect()
    }
    fn package() -> (Vec<u8>, Offer) {
        let mut zip = zip::ZipWriter::new(io::Cursor::new(Vec::new()));
        for (name, data) in [(EXE, "new"), ("README.md", "do not extract")] {
            zip.start_file(name, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(data.as_bytes()).unwrap();
        }
        let bytes = zip.finish().unwrap().into_inner();
        let offer = Offer {
            channel: "rust".into(),
            version: "0.2.17".into(),
            build: 20,
            windows: Payload {
                size: bytes.len() as u64,
                sha256: sha(&bytes),
                exe_size: 3,
                exe_sha256: sha(b"new"),
                signature: String::new(),
            },
        };
        (bytes, offer)
    }
    #[test]
    fn publisher_and_version_bind_both_digests() {
        let (_, mut offer) = package();
        let rng = ring::rand::SystemRandom::new();
        let pair = signature::Ed25519KeyPair::from_pkcs8(
            signature::Ed25519KeyPair::generate_pkcs8(&rng)
                .unwrap()
                .as_ref(),
        )
        .unwrap();
        let key = pair.public_key().as_ref();
        offer.windows.signature = STANDARD.encode(pair.sign(offer.message().as_bytes()).as_ref());
        let expected = [0, 2, 17, 20];
        assert!(offer.verify(key, expected).is_ok());
        assert!(offer.verify(KEY, expected).is_err());
        assert!(offer.verify(key, [0, 2, 17, 19]).is_err());
        offer.windows.exe_size += 1;
        assert!(offer.verify(key, expected).is_err());
        offer.windows.exe_size -= 1;
        offer.windows.sha256 = sha(b"replacement");
        assert!(offer.verify(key, expected).is_err());
    }
    #[test]
    fn cancelled_corrupt_and_modified_files_leave_the_install_untouched() {
        let dir = tempfile::tempdir().unwrap();
        let exe = dir.path().join("Dock Player.exe");
        std::fs::write(&exe, b"old").unwrap();
        let (zip, offer) = package();
        let read = |p: &Progress, data: &[u8]| p.extract(data, dir.path(), &offer.windows);
        let cancelled = Progress::default();
        cancelled.cancel();
        assert!(read(&cancelled, &zip).is_err());
        let progress = Progress::default();
        assert!(read(&progress, &zip[..zip.len() - 1]).is_err());
        let mut damaged = zip.clone();
        damaged[27] ^= 1;
        assert!(read(&progress, &damaged).is_err());
        let ready = read(&progress, &zip).unwrap();
        assert_eq!(progress.fraction(), 1.);
        std::fs::write(&ready.file, b"bad").unwrap();
        assert!(ready.swap(exe.clone()).is_err());
        assert_eq!(std::fs::read(&exe).unwrap(), b"old");
        let applied = read(&progress, &zip).unwrap().swap(exe.clone()).unwrap();
        assert_eq!(std::fs::read(&exe).unwrap(), b"new");
        applied.rollback().unwrap();
        assert_eq!(std::fs::read(&exe).unwrap(), b"old");
        assert_eq!(dir.path().read_dir().unwrap().count(), 1);
    }
}
