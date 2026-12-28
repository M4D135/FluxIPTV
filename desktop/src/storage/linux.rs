//! Store through libsecret using stdin. Only opaque account IDs are arguments.
use super::{UNAVAILABLE, VAULT};
use std::io::Write;
use std::process::{Command, Stdio};
fn invoke(operation: &str, id: &str, data: Option<&[u8]>) -> Result<Vec<u8>, String> {
    let mut cmd = Command::new("/usr/bin/secret-tool");
    cmd.arg(operation);
    if data.is_some() {
        cmd.arg("--label=Dock Player");
    }
    let mut child = cmd
        .args(["application", VAULT, "source", id])
        .stdin(if data.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| UNAVAILABLE)?;
    let sent = match data {
        Some(input) => child
            .stdin
            .take()
            .ok_or(UNAVAILABLE)?
            .write_all(input)
            .is_ok(),
        None => true,
    };
    let output = child.wait_with_output().map_err(|_| UNAVAILABLE)?;
    if !sent || !output.status.success() {
        return Err(UNAVAILABLE.into());
    }
    Ok(output.stdout)
}
pub(super) fn write(id: &str, data: &[u8]) -> Result<(), String> {
    invoke("store", id, Some(data)).map(drop)
}
pub(super) fn read(id: &str) -> Result<Vec<u8>, String> {
    invoke("lookup", id, None)
}
pub(super) fn remove(id: &str) -> Result<(), String> {
    invoke("clear", id, None).map(drop)
}
