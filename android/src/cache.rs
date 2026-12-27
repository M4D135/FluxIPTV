//! An encrypted, streamed snapshot. Only the UI that still owns the import may
//! publish the completed file. A cancelled or superseded worker only removes its temp file.
mod records;
use dock_core::{Catalog, Source};
use flate2::{read::MultiGzDecoder, write::GzEncoder, Compression};
use ring::{
    aead::{Aad, LessSafeKey, Nonce, UnboundKey, AES_256_GCM},
    rand::{SecureRandom, SystemRandom},
};
use serde::{Deserialize, Serialize};
use std::fs::{File, OpenOptions};
use std::io::{self, BufReader, BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use zeroize::Zeroizing;

const MAGIC: &[u8] = b"DockTV\x03";
const MAX_HEADER: usize = 24 * 1024 * 1024;
const CHUNK: usize = 64 * 1024;
const MAX_RAW: u64 = 512 * 1024 * 1024;
pub const WRAPPED: usize = 12 + 32 + 16;
pub type Key = Zeroizing<[u8; 32]>;
pub trait Vault {
    fn wrap(&mut self, data: &Key) -> io::Result<[u8; WRAPPED]>;
    fn unwrap_key(&mut self, envelope: &[u8; WRAPPED]) -> io::Result<Key>;
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Header {
    pub source: Source,
    pub guide: Option<String>,
    // Legacy snapshots could store the manual URL in the provider slot too.
    // Once changed, do not resurrect that old address on the next cold start.
    #[serde(default)]
    pub stale_guide: Option<bool>,
    pub saved: u64,
    #[serde(default)]
    pub mpeg: bool,
    #[serde(skip)]
    pub volatile: bool,
}
#[derive(Default)]
pub struct SourceOptions {
    pub name: String,
    pub mpeg: bool,
    pub volatile: bool,
}

pub fn invalid() -> io::Error {
    io::Error::other("Coffre indisponible ou catalogue incomplet.")
}

pub fn slot_file(dir: &Path, slot: u8) -> PathBuf {
    dir.join(format!("catalogue-{slot}.dat"))
}

// Survives process death during a large restore or the first render. A manual
// reopen/refresh from Sources is still available and removes the marker once
// the catalogue has actually reached the screen.
fn marker(dir: &Path, slot: u8) -> PathBuf {
    dir.join(format!("restoring-{slot}"))
}
pub fn start_restore(dir: &Path, slot: u8) -> io::Result<()> {
    if slot >= 8 {
        return Err(invalid());
    }
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(marker(dir, slot))?
        .sync_all()
}
pub fn finish_restore(dir: &Path, slot: u8) {
    let _ = std::fs::remove_file(marker(dir, slot));
}

/// A normal activity teardown or Back must not be mistaken for a crash.
/// Only an abrupt process death leaves this file for the next cold start.
pub struct RestoreMarker(PathBuf);
impl RestoreMarker {
    pub fn automatic(dir: &Path, slot: u8) -> io::Result<Self> {
        start_restore(dir, slot)?;
        Ok(Self(marker(dir, slot)))
    }
    /// A successful manual reopen may reclaim a marker from a previous crash.
    pub fn manual(dir: &Path, slot: u8) -> Self {
        let _ = start_restore(dir, slot);
        Self(marker(dir, slot))
    }
}
impl Drop for RestoreMarker {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// Never replace a readable snapshot by one too large for the next launch.
struct Limit<W> {
    target: W,
    left: u64,
}
impl<W: Write> Write for Limit<W> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if bytes.len() as u64 > self.left {
            return Err(invalid());
        }
        let n = self.target.write(bytes)?;
        self.left -= n as u64;
        Ok(n)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.target.flush()
    }
}

pub struct Prepared {
    temporary: PathBuf,
    destination: PathBuf,
}
impl Prepared {
    pub fn publish(self) -> io::Result<()> {
        std::fs::rename(&self.temporary, &self.destination)
    }
}
impl Drop for Prepared {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.temporary);
    }
}

struct Stream {
    key: LessSafeKey,
    slot: u8,
    index: u64,
}
impl Stream {
    fn new(secret: &Key, slot: u8) -> io::Result<Self> {
        let key = UnboundKey::new(&AES_256_GCM, secret.as_ref()).map_err(|_| invalid())?;
        Ok(Self {
            key: LessSafeKey::new(key),
            slot,
            index: 0,
        })
    }
    // A fresh data key is generated for every new file. Header, compressed
    // chunks and the authenticated end marker have disjoint nonce positions.
    fn next(&mut self) -> io::Result<Nonce> {
        let mut bytes = [0; 12];
        bytes[4..].copy_from_slice(&self.index.to_be_bytes());
        self.index = self.index.checked_add(1).ok_or_else(invalid)?;
        Ok(Nonce::assume_unique_for_key(bytes))
    }
    fn seal(&mut self, out: &mut impl Write, buf: &mut Vec<u8>) -> io::Result<()> {
        if buf.len() > CHUNK {
            return Err(invalid());
        }
        let nonce = self.next()?;
        self.key
            .seal_in_place_append_tag(nonce, Aad::from([self.slot]), buf)
            .map_err(|_| invalid())?;
        out.write_all(&(buf.len() as u32).to_be_bytes())?;
        out.write_all(buf)?;
        buf.clear();
        Ok(())
    }
    fn open(&mut self, input: &mut impl Read, buf: &mut Vec<u8>) -> io::Result<()> {
        let mut size = [0; 4];
        input.read_exact(&mut size)?;
        let len = u32::from_be_bytes(size) as usize;
        if !(16..=CHUNK + 16).contains(&len) {
            return Err(invalid());
        }
        buf.resize(len, 0);
        input.read_exact(buf)?;
        let nonce = self.next()?;
        let n = self
            .key
            .open_in_place(nonce, Aad::from([self.slot]), buf)
            .map_err(|_| invalid())?
            .len();
        buf.truncate(n);
        Ok(())
    }
}

struct Seal<W> {
    stream: Stream,
    out: W,
    buf: Vec<u8>,
}
impl<W: Write> Write for Seal<W> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let n = bytes.len().min(CHUNK - self.buf.len());
        self.buf.extend_from_slice(&bytes[..n]);
        if self.buf.len() == CHUNK {
            self.stream.seal(&mut self.out, &mut self.buf)?;
        }
        Ok(n)
    }
    fn flush(&mut self) -> io::Result<()> {
        if !self.buf.is_empty() {
            self.stream.seal(&mut self.out, &mut self.buf)?;
        }
        self.out.flush()
    }
}
struct Open<R> {
    stream: Stream,
    input: R,
    buf: Vec<u8>,
    at: usize,
    end: bool,
}
impl<R: Read> Read for Open<R> {
    fn read(&mut self, bytes: &mut [u8]) -> io::Result<usize> {
        if self.end || bytes.is_empty() {
            return Ok(0);
        }
        if self.at == self.buf.len() {
            self.end = true;
            self.stream.open(&mut self.input, &mut self.buf)?;
            self.at = 0;
            if self.buf.is_empty() {
                if self.input.read(&mut [0u8; 1])? != 0 {
                    return Err(invalid());
                }
                return Ok(0);
            }
            self.end = false;
        }
        let n = bytes.len().min(self.buf.len() - self.at);
        bytes[..n].copy_from_slice(&self.buf[self.at..self.at + n]);
        self.at += n;
        Ok(n)
    }
}
pub fn prepare(
    dir: &Path,
    slot: u8,
    header: &Header,
    catalog: &Catalog,
    vault: &mut impl Vault,
) -> io::Result<Prepared> {
    if catalog.items.is_empty() {
        return Err(invalid());
    }
    prepare_snapshot(dir, slot, header, vault, |writer| {
        let mut encoder = GzEncoder::new(writer, Compression::fast());
        records::write(
            &mut Limit {
                target: &mut encoder,
                left: MAX_RAW - 1,
            },
            catalog,
        )?;
        encoder.finish()?;
        Ok(())
    })
}

/// The XMLTV override belongs to this source only. Rewrap its compressed
/// snapshot directly, without refetching or materializing a second catalogue.
/// Publication is left to the activity so Back cancels the entire operation.
pub fn set_guide(
    dir: &Path,
    slot: u8,
    url: Option<String>,
    mirrored: bool,
    vault: &mut impl Vault,
) -> io::Result<(Prepared, bool)> {
    let (mut header, mut body) = read(dir, slot, vault)?;
    let stale = header
        .stale_guide
        .unwrap_or(mirrored && header.guide.is_some());
    header.stale_guide = Some(stale);
    header.guide = url;
    prepare_snapshot(dir, slot, &header, vault, |writer| {
        if io::copy(&mut body, writer)? == 0 || !body.end {
            return Err(invalid());
        }
        Ok(())
    })
    .map(|pending| (pending, stale))
}

fn prepare_snapshot(
    dir: &Path,
    slot: u8,
    header: &Header,
    vault: &mut impl Vault,
    body: impl FnOnce(&mut Seal<BufWriter<File>>) -> io::Result<()>,
) -> io::Result<Prepared> {
    if slot >= 8 {
        return Err(invalid());
    }
    let mut secret = Zeroizing::new([0u8; 32]);
    let random = SystemRandom::new();
    random.fill(secret.as_mut()).map_err(|_| invalid())?;
    let envelope = vault.wrap(&secret)?;
    let mut id = [0; 8];
    random.fill(&mut id).map_err(|_| invalid())?;
    let temporary = dir.join(format!("pending-{:016x}.tmp", u64::from_be_bytes(id)));
    let file = OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&temporary)?;
    let pending = Prepared {
        temporary,
        destination: slot_file(dir, slot),
    };
    let mut out = BufWriter::new(file);
    out.write_all(MAGIC)?;
    out.write_all(&envelope)?;
    let stream = Stream::new(&secret, slot)?;
    let mut writer = Seal {
        stream,
        out,
        buf: Vec::with_capacity(CHUNK + 16),
    };
    {
        let limited = Limit {
            target: &mut writer,
            left: MAX_HEADER as u64,
        };
        let mut header_writer = BufWriter::with_capacity(CHUNK, limited);
        serde_json::to_writer(&mut header_writer, header)?;
        header_writer.flush()?;
    }
    writer.stream.seal(&mut writer.out, &mut writer.buf)?;
    body(&mut writer)?;
    writer.flush()?;
    writer.stream.seal(&mut writer.out, &mut writer.buf)?;
    writer.out.flush()?;
    writer.out.get_ref().sync_all()?;
    Ok(pending)
}
fn read(
    dir: &Path,
    slot: u8,
    vault: &mut impl Vault,
) -> io::Result<(Header, Open<BufReader<File>>)> {
    let mut input = BufReader::new(File::open(slot_file(dir, slot))?);
    let mut magic = [0; MAGIC.len()];
    input.read_exact(&mut magic)?;
    if magic != MAGIC {
        return Err(invalid());
    }
    let mut envelope = [0; WRAPPED];
    input.read_exact(&mut envelope)?;
    let mut stream = Stream::new(&vault.unwrap_key(&envelope)?, slot)?;
    let mut buf = Vec::new();
    let mut bytes = Zeroizing::new(Vec::new());
    loop {
        stream.open(&mut input, &mut buf)?;
        if buf.is_empty() {
            break;
        }
        if buf.len() + bytes.len() > MAX_HEADER {
            return Err(invalid());
        }
        bytes.extend_from_slice(&buf);
    }
    let header = serde_json::from_slice(&bytes).map_err(|_| invalid())?;
    Ok((
        header,
        Open {
            stream,
            input,
            buf,
            at: 0,
            end: false,
        },
    ))
}
pub fn header(dir: &Path, slot: u8, vault: &mut impl Vault) -> io::Result<Header> {
    read(dir, slot, vault).map(|p| p.0)
}
pub fn restore(dir: &Path, slot: u8, vault: &mut impl Vault) -> io::Result<(Header, Catalog)> {
    let (header, reader) = read(dir, slot, vault)?;
    let mut raw = BufReader::new(MultiGzDecoder::new(reader)).take(MAX_RAW);
    let mut catalog = records::read(&mut raw)?;
    if header.stale_guide == Some(true) {
        catalog.guide_url = None;
    }
    if raw.limit() == 0
        || catalog.items.is_empty()
        || !raw.into_inner().into_inner().into_inner().end
    {
        return Err(invalid());
    }
    Ok((header, catalog))
}

#[cfg(test)]
#[path = "../tests/unit/cache.rs"]
mod tests;

/// Re-entering an Xtream login can renew its password. Search only existing
/// envelopes, in the import worker; an unreadable slot is never considered
/// free. Keep a custom guide attached to the same account. Do not copy
/// grants or bookmarks across different users or different servers.
pub fn incoming(
    dir: &Path,
    active: Option<u8>,
    h: &mut Header,
    vault: &mut impl Vault,
) -> Result<u8, String> {
    let identity = matches!(h.source, Source::Xtream { .. }).then(|| h.source.id());
    let mut free = None;
    for slot in active
        .into_iter()
        .filter(|n| *n < 8)
        .chain((0..8).filter(|n| Some(*n) != active))
    {
        let path = slot_file(dir, slot);
        if !path.try_exists().unwrap_or(true) {
            free = Some(free.unwrap_or(slot));
            continue;
        }
        let Some(identity) = identity.as_ref() else {
            continue;
        };
        if let Ok(previous) = header(dir, slot, vault) {
            if matches!(previous.source, Source::Xtream { .. }) && previous.source.id() == *identity
            {
                h.guide = previous.guide;
                return Ok(slot);
            }
        }
    }
    free.ok_or_else(|| "Aucun emplacement libre. Retirez d’abord une ancienne source.".into())
}
