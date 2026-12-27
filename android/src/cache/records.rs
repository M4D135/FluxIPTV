//! Versioned payload inside the authenticated gzip stream. The v3 source
//! envelope is unchanged so existing catalogues and manual refresh still work.
//! Serialize JSON one row at a time into a reusable buffer. Do not send each
//! JSON punctuation mark to deflate, or feed serde one byte at a time.
use super::{invalid, Catalog, CHUNK, MAX_RAW};
use dock_core::Item;
use std::io::{self, BufRead, Read, Write};

const ROWS: &[u8] = b"DockRows1 ";
const ROW_LIMIT: usize = 16 * 1024 * 1024;
fn valid_count(n: usize) -> io::Result<()> {
    if n == 0 || n > MAX_RAW as usize / std::mem::size_of::<Item>() {
        return Err(invalid());
    }
    Ok(())
}
pub(super) fn write(out: &mut impl Write, catalog: &Catalog) -> io::Result<()> {
    valid_count(catalog.items.len())?;
    let mut buffer = Vec::with_capacity(CHUNK * 2);
    buffer.extend_from_slice(ROWS);
    serde_json::to_writer(&mut buffer, &(catalog.items.len(), &catalog.guide_url))?;
    buffer.push(b'\n');
    if buffer.len() > ROW_LIMIT {
        return Err(invalid());
    }
    for item in &catalog.items {
        let start = buffer.len();
        serde_json::to_writer(&mut buffer, item)?;
        buffer.push(b'\n');
        if buffer.len() - start > ROW_LIMIT {
            return Err(invalid());
        }
        if buffer.len() >= CHUNK {
            out.write_all(&buffer)?;
            buffer.clear();
        }
    }
    out.write_all(&buffer)
}
fn line(input: &mut impl BufRead, buf: &mut Vec<u8>) -> io::Result<()> {
    buf.clear();
    input.take(ROW_LIMIT as u64).read_until(b'\n', buf)?;
    if buf.pop() != Some(b'\n') {
        return Err(invalid());
    }
    Ok(())
}
pub(super) fn read(input: &mut impl BufRead) -> io::Result<Catalog> {
    if input.fill_buf()?.first() != Some(&b'D') {
        // Legacy catalogue serialized as one JSON object. No rewrite until
        // the next successful user-initiated refresh.
        return serde_json::from_reader(input).map_err(|_| invalid());
    }
    let mut row = Vec::with_capacity(512);
    line(input, &mut row)?;
    let (n, guide_url): (usize, Option<String>) =
        serde_json::from_slice(row.strip_prefix(ROWS).ok_or_else(invalid)?)
            .map_err(|_| invalid())?;
    valid_count(n)?;
    let mut items = Vec::new();
    items.try_reserve_exact(n).map_err(|_| invalid())?;
    for _ in 0..n {
        line(input, &mut row)?;
        items.push(serde_json::from_slice(&row).map_err(|_| invalid())?);
    }
    // Read through the gzip trailer, authenticated empty record and EOF.
    if !input.fill_buf()?.is_empty() {
        return Err(invalid());
    }
    Ok(Catalog { items, guide_url })
}
