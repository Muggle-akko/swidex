#![cfg(windows)]

use std::{io, mem, ptr, slice};
use windows_sys::Win32::{
    Foundation::ERROR_NOT_FOUND,
    Security::Credentials::{
        CredDeleteW, CredFree, CredReadW, CredWriteW, CREDENTIALW, CRED_PERSIST_LOCAL_MACHINE,
        CRED_TYPE_GENERIC,
    },
};

fn target(account: &str) -> Vec<u16> {
    format!("dev.awu.swidex/{account}")
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect()
}

pub fn store(account: &str, secret: &str) -> io::Result<()> {
    let mut target = target(account);
    // The structure borrows both buffers for the duration of CredWriteW.
    let mut credential: CREDENTIALW = unsafe { mem::zeroed() };
    credential.Type = CRED_TYPE_GENERIC;
    credential.TargetName = target.as_mut_ptr();
    credential.CredentialBlobSize = secret.len().try_into().map_err(io::Error::other)?;
    credential.CredentialBlob = secret.as_ptr().cast_mut();
    credential.Persist = CRED_PERSIST_LOCAL_MACHINE;
    if unsafe { CredWriteW(&credential, 0) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

pub fn read(account: &str) -> io::Result<Option<String>> {
    let target = target(account);
    let mut credential = ptr::null_mut();
    if unsafe { CredReadW(target.as_ptr(), CRED_TYPE_GENERIC, 0, &mut credential) } == 0 {
        let error = io::Error::last_os_error();
        return if error.raw_os_error() == Some(ERROR_NOT_FOUND as i32) {
            Ok(None)
        } else {
            Err(error)
        };
    }
    let result = unsafe {
        let blob = &*credential;
        let bytes = if blob.CredentialBlobSize == 0 {
            &[]
        } else {
            slice::from_raw_parts(blob.CredentialBlob, blob.CredentialBlobSize as usize)
        };
        let value = String::from_utf8(bytes.to_vec()).map_err(io::Error::other);
        CredFree(credential.cast());
        value
    };
    result.map(Some)
}

pub fn delete(account: &str) -> io::Result<()> {
    let target = target(account);
    if unsafe { CredDeleteW(target.as_ptr(), CRED_TYPE_GENERIC, 0) } == 0 {
        let error = io::Error::last_os_error();
        if error.raw_os_error() != Some(ERROR_NOT_FOUND as i32) {
            return Err(error);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn credential_manager_round_trip() {
        let account = format!("swidex-provider-ci-{}", std::process::id());
        let expected = "fake-windows-test-key";
        store(&account, expected).unwrap();
        let actual = read(&account);
        delete(&account).unwrap();
        assert_eq!(actual.unwrap().as_deref(), Some(expected));
        assert!(read(&account).unwrap().is_none());
    }
}
