//! Current user's local Windows Credential Manager. No credential roaming.
use super::{UNAVAILABLE, VAULT};
use windows_sys::Win32::Security::Credentials::*;

fn name(id: &str) -> Vec<u16> {
    format!("{VAULT}/{id}").encode_utf16().chain([0]).collect()
}
pub(super) fn write(id: &str, data: &[u8]) -> Result<(), String> {
    if data.is_empty() || data.len() > CRED_MAX_CREDENTIAL_BLOB_SIZE as usize {
        return Err("Source trop longue pour le coffre Windows.".into());
    }
    let mut name = name(id);
    let mut bytes = data.to_vec();
    let cred = CREDENTIALW {
        Type: CRED_TYPE_GENERIC,
        TargetName: name.as_mut_ptr(),
        CredentialBlobSize: bytes.len() as u32,
        CredentialBlob: bytes.as_mut_ptr(),
        Persist: CRED_PERSIST_LOCAL_MACHINE,
        ..Default::default()
    };
    // SAFETY: name is NUL terminated and both buffers outlive this synchronous call.
    if unsafe { CredWriteW(&cred, 0) } == 0 {
        return Err(UNAVAILABLE.into());
    }
    Ok(())
}
pub(super) fn read(id: &str) -> Result<Vec<u8>, String> {
    let mut ptr = std::ptr::null_mut();
    let name = name(id);
    // SAFETY: CredReadW initializes one owned CREDENTIALW on success. Its blob
    // remains valid until CredFree, which is called once after copying.
    unsafe {
        if CredReadW(name.as_ptr(), CRED_TYPE_GENERIC, 0, &mut ptr) == 0 || ptr.is_null() {
            return Err(UNAVAILABLE.into());
        }
        let size = (*ptr).CredentialBlobSize;
        let data = (*ptr).CredentialBlob;
        let result = if data.is_null() || size == 0 || size > CRED_MAX_CREDENTIAL_BLOB_SIZE {
            Err(UNAVAILABLE.into())
        } else {
            Ok(std::slice::from_raw_parts(data, size as usize).to_vec())
        };
        CredFree(ptr.cast());
        result
    }
}
pub(super) fn remove(id: &str) -> Result<(), String> {
    let name = name(id);
    // SAFETY: name is NUL terminated and alive until CredDeleteW returns.
    if unsafe { CredDeleteW(name.as_ptr(), CRED_TYPE_GENERIC, 0) } == 0
        && std::io::Error::last_os_error().raw_os_error() != Some(1168)
    {
        return Err(UNAVAILABLE.into());
    }
    Ok(())
}
