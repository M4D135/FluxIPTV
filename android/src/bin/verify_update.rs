//! Offline validation of a *test* upgrade. Nothing is downloaded or installed.
//! Use a previously trusted APK, a candidate and the locally supplied checksum.
//! The publisher's certificate is checked independently of the checksum.
use ring::digest::{Context, SHA256};
use std::{
    env,
    fs::File,
    io::{self, Read, Write},
    path::Path,
    process::Command,
};

const MAX_PACKAGE: u64 = 160 * 1024 * 1024;
const MAX_PROOF: u64 = 512;
const ID: &str = "fr.estrasse.flux.rust";
#[derive(PartialEq, Eq, Debug, Clone, Copy)]
enum Failure {
    Network,
    Storage,
    Conflict,
    Incompatible,
    Blocked,
    Aborted,
    Invalid,
    Proof,
    Unknown,
}
fn installer(status: i32, message: &str) -> Failure {
    use Failure::*;
    let text = message.to_ascii_uppercase();
    let has = |words: &[&str]| words.iter().any(|w| text.contains(w));
    match status {
        2 => Blocked,
        3 => Aborted,
        4 => Invalid,
        5 => Conflict,
        6 => Storage,
        7 => Incompatible,
        _ if has(&[
            "ENOSPC",
            "NO SPACE LEFT",
            "INSUFFICIENT_STORAGE",
            "NOT ENOUGH SPACE",
        ]) =>
        {
            Storage
        }
        _ if has(&[
            "UPDATE_INCOMPATIBLE",
            "SIGNATURES DO NOT MATCH",
            "VERSION_DOWNGRADE",
            "SHARED_USER_INCOMPATIBLE",
        ]) =>
        {
            Conflict
        }
        _ if has(&["NO_MATCHING_ABIS", "OLDER_SDK", "MISSING_FEATURE"]) => Incompatible,
        _ if has(&["USER_RESTRICTED", "VERIFICATION_FAILURE"]) => Blocked,
        _ if has(&["ABORTED", "USER REJECTED"]) => Aborted,
        _ if has(&["INVALID_APK", "PARSE_FAILED"]) => Invalid,
        _ => Unknown,
    }
}
fn interruption(e: &io::Error, complete: bool) -> Failure {
    if installer(1, &e.to_string()) == Failure::Storage {
        Failure::Storage
    } else if !complete {
        Failure::Network
    } else {
        Failure::Unknown
    }
}
fn detail(msg: &str) -> String {
    msg.split(|c: char| c.is_control() || c.is_whitespace())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(160)
        .collect()
}
fn room(n: u64) -> u64 {
    if n == 0 {
        0
    } else {
        n.saturating_mul(2).saturating_add(32 * 1024 * 1024)
    }
}
fn announced(version: &str, build: i64) -> bool {
    (1..=i32::MAX as i64).contains(&build)
        && version.split('.').count() <= 3
        && version
            .split('.')
            .all(|v| (1..=9).contains(&v.len()) && v.bytes().all(|b| b.is_ascii_digit()))
}
fn proof(line: &str, name: &str) -> Option<String> {
    if line.len() > MAX_PROOF as usize || name.is_empty() || name.contains(['\n', '\r', '/', '\\'])
    {
        return None;
    }
    let line = line
        .strip_suffix("\r\n")
        .or_else(|| line.strip_suffix('\n'))
        .unwrap_or(line);
    let digest = line.get(..64)?;
    if !digest.bytes().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let tail = &line[64..];
    if tail
        .strip_prefix("  ")
        .or_else(|| tail.strip_prefix(" *"))?
        != name
    {
        return None;
    }
    Some(digest.to_ascii_lowercase())
}
fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
/// The bytes already held are read into the same digest, never written twice.
fn copy(
    mut held: impl Read,
    mut rest: impl Read,
    mut output: impl Write,
    expected: &str,
    mut progress: impl FnMut(u64),
) -> io::Result<bool> {
    let mut hash = Context::new(&SHA256);
    let mut bytes = [0u8; 64 * 1024];
    let mut total = 0u64;
    for (input, append) in [
        (&mut held as &mut dyn Read, false),
        (&mut rest as &mut dyn Read, true),
    ] {
        loop {
            let n = input.read(&mut bytes)?;
            if n == 0 {
                break;
            }
            total += n as u64;
            if total > MAX_PACKAGE {
                return Ok(false);
            }
            hash.update(&bytes[..n]);
            if append {
                output.write_all(&bytes[..n])?
            }
            progress(total);
        }
    }
    Ok(total != 0 && hex(hash.finish().as_ref()) == expected)
}
struct Package {
    build: i64,
    version: String,
    signer: String,
}
fn inspect(tools: &Path, file: &Path) -> Result<Package, Failure> {
    let package = std::fs::canonicalize(file).map_err(|_| Failure::Invalid)?;
    let inspect = |binary: &str, args: &[&str]| -> Result<String, Failure> {
        let out = Command::new(tools.join(binary))
            .args(args)
            .arg(&package)
            .output()
            .map_err(|_| Failure::Unknown)?;
        if !out.status.success() {
            return Err(Failure::Invalid);
        }
        String::from_utf8(out.stdout).map_err(|_| Failure::Invalid)
    };
    let sign = inspect("apksigner", &["verify", "--print-certs"])?;
    let certs: Vec<_> = sign
        .lines()
        .filter_map(|s| {
            s.split_once(" certificate SHA-256 digest: ")
                .map(|v| v.1.trim())
        })
        .collect();
    if certs.len() != 1 || certs[0].len() != 64 || !certs[0].bytes().all(|c| c.is_ascii_hexdigit())
    {
        return Err(Failure::Conflict);
    }
    let metadata = inspect("aapt", &["dump", "badging"])?;
    let row = metadata
        .lines()
        .find(|line| line.starts_with("package: "))
        .ok_or(Failure::Invalid)?;
    let field = |key: &str| {
        row.split_once(key)
            .and_then(|(_, s)| s.split_once('\''))
            .map(|(s, _)| s)
            .ok_or(Failure::Invalid)
    };
    if field("name='")? != ID {
        return Err(Failure::Conflict);
    }
    let build: i64 = field("versionCode='")?
        .parse()
        .map_err(|_| Failure::Invalid)?;
    let version = field("versionName='")?.to_owned();
    if !announced(&version, build) {
        return Err(Failure::Invalid);
    }
    let abi = metadata
        .lines()
        .find(|s| s.starts_with("native-code:"))
        .ok_or(Failure::Incompatible)?;
    if !["'arm64-v8a'", "'armeabi-v7a'", "'x86_64'"]
        .iter()
        .all(|s| abi.contains(s))
    {
        return Err(Failure::Incompatible);
    }
    Ok(Package {
        build,
        version,
        signer: certs[0].to_owned(),
    })
}
fn compatible(previous: &Package, next: &Package) -> Result<(), Failure> {
    if previous.signer != next.signer || next.build <= previous.build {
        Err(Failure::Conflict)
    } else {
        Ok(())
    }
}
fn verify(old: &Path, next: &Path, receipt: &Path) -> Result<(), Failure> {
    let tools = env::var_os("BUILD_TOOLS").ok_or(Failure::Unknown)?;
    let mut line = String::new();
    File::open(receipt)
        .and_then(|f| f.take(MAX_PROOF + 1).read_to_string(&mut line))
        .map_err(|_| Failure::Proof)?;
    let name = next
        .file_name()
        .and_then(|s| s.to_str())
        .ok_or(Failure::Invalid)?;
    let digest = proof(&line, name).ok_or(Failure::Proof)?;
    let file = File::open(next).map_err(|_| Failure::Invalid)?;
    let mut size = 0;
    if !copy(io::empty(), file, io::sink(), &digest, |n| size = n)
        .map_err(|e| interruption(&e, true))?
    {
        return Err(Failure::Proof);
    }
    let old = inspect(tools.as_ref(), old)?;
    let next = inspect(tools.as_ref(), next)?;
    compatible(&old, &next)?;
    println!(
        "{} → {} · signatures et empreinte vérifiées · espace conseillé {} octets",
        old.version,
        next.version,
        room(size)
    );
    Ok(())
}
fn main() -> Result<(), Failure> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    match args.as_slice() {
        [cmd, code, line] if cmd == "--installer" => {
            let status = code
                .to_string_lossy()
                .parse()
                .map_err(|_| Failure::Unknown)?;
            println!("{:?}", installer(status, &detail(&line.to_string_lossy())));
            Ok(())
        }
        [old, next, receipt] => verify(old.as_ref(), next.as_ref(), receipt.as_ref()),
        _ => {
            eprintln!("verify_update ancien.apk nouveau.apk nouveau.apk.sha256");
            Err(Failure::Invalid)
        }
    }
}
#[cfg(test)]
#[path = "../../tests/unit/updates.rs"]
mod tests;
