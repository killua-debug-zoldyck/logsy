//! File IDs and remote-file detection through Win32
//! `GetFileInformationByHandleEx`.
//!
//! Safe Rust is not enough here. The standard library exposes neither the
//! 128-bit `FILE_ID_INFO` that ReFS needs (`MetadataExt::file_index` is
//! unstable and only 64 bits) nor whether a handle is on a network share,
//! so this module calls Win32 through `windows-sys`. It allows `unsafe` for
//! that call only (ADR 0006), and every block states why it is sound.
#![allow(unsafe_code)]

use std::ffi::c_void;
use std::fs::File;
use std::io;
use std::os::windows::io::AsRawHandle;

use windows_sys::Win32::Storage::FileSystem::{
    FILE_ID_INFO, FILE_INFO_BY_HANDLE_CLASS, FILE_REMOTE_PROTOCOL_INFO, FileIdInfo,
    FileRemoteProtocolInfo, GetFileInformationByHandleEx,
};

/// Windows error codes (from `winerror.h`) meaning that the file system or
/// the remote server does not provide the requested information.
const UNSUPPORTED_ERRORS: [i32; 3] = [
    1,  // ERROR_INVALID_FUNCTION
    50, // ERROR_NOT_SUPPORTED
    87, // ERROR_INVALID_PARAMETER
];

/// A file's identity for its whole life: the volume's serial number and the
/// 128-bit file ID within it (`FILE_ID_INFO`). Two handles have equal IDs
/// exactly when they refer to the same file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct FileId {
    volume_serial: u64,
    id: [u8; 16],
}

impl FileId {
    /// An ID from its parts, as [`volume_serial`](Self::volume_serial) and
    /// [`file`](Self::file) gave them before they were stored.
    pub fn from_parts(volume_serial: u64, id: [u8; 16]) -> Self {
        Self { volume_serial, id }
    }

    /// The volume's serial number.
    pub fn volume_serial(&self) -> u64 {
        self.volume_serial
    }

    /// The file's ID within the volume.
    pub fn file(&self) -> [u8; 16] {
        self.id
    }
}

/// The open file's ID, or `None` where IDs are not reliable: on a network
/// share (SMB servers may not keep IDs stable) or a file system without
/// them.
pub(crate) fn exact_file_id(file: &File) -> io::Result<Option<FileId>> {
    if is_remote(file)? {
        return Ok(None);
    }
    let Some(info) = query::<FILE_ID_INFO>(file)? else {
        return Ok(None);
    };
    // Some file systems report success with an all-zero ID: no ID at all.
    if info.FileId.Identifier == [0; 16] {
        return Ok(None);
    }
    Ok(Some(FileId {
        volume_serial: info.VolumeSerialNumber,
        id: info.FileId.Identifier,
    }))
}

/// Whether the file is on a network share: only remote files answer the
/// remote-protocol query.
fn is_remote(file: &File) -> io::Result<bool> {
    Ok(query::<FILE_REMOTE_PROTOCOL_INFO>(file)?.is_some())
}

/// An output structure of `GetFileInformationByHandleEx`, tied to the one
/// information class that fills it, so that no call can pair a class with
/// the wrong structure.
///
/// The `unsafe` block in [`query`] relies on every implementation: `CLASS`
/// must be the class whose output structure is `Self`, and `Self` must
/// consist of integers (or unions of integers) only, so that any bit
/// pattern the call writes is a valid `Self`. The trait is private and has
/// the two implementations below; check both rules when adding one.
trait HandleInfo: Copy + Default {
    /// The information class whose output structure is `Self`.
    const CLASS: FILE_INFO_BY_HANDLE_CLASS;
}

impl HandleInfo for FILE_ID_INFO {
    const CLASS: FILE_INFO_BY_HANDLE_CLASS = FileIdInfo;
}

impl HandleInfo for FILE_REMOTE_PROTOCOL_INFO {
    const CLASS: FILE_INFO_BY_HANDLE_CLASS = FileRemoteProtocolInfo;
}

/// An output buffer aligned to 8 bytes. The kernel checks the alignment of
/// information buffers and fails with `ERROR_NOACCESS` when a structure
/// whose own alignment is 4 (such as `FILE_REMOTE_PROTOCOL_INFO`) happens to
/// sit at an address that is not a multiple of 8.
#[repr(C, align(8))]
struct Aligned<T>(T);

/// Information `T` of `file`, or `None` if the file system does not
/// provide that class.
fn query<T: HandleInfo>(file: &File) -> io::Result<Option<T>> {
    let mut info = Aligned(T::default());
    // The output structures are a few dozen bytes; the cast cannot truncate.
    // The buffer is the inner `T`: `Aligned` adds only trailing padding.
    let size = size_of::<T>() as u32;
    let buffer: *mut c_void = std::ptr::from_mut(&mut info).cast();
    // SAFETY: `file` owns an open handle that stays valid for the whole call
    // because `file` is borrowed. `buffer` points to `info`, a live,
    // writable, initialised `T` at offset 0 of an 8-byte-aligned
    // `Aligned<T>` (`repr(C)`), and `size` is exactly `size_of::<T>()`, so
    // the call writes only within it. `T::CLASS` is the class whose output
    // structure is `T`, and `T` consists of integers and unions of integers,
    // valid for any bit pattern the call writes: both are the rules of
    // `HandleInfo`, which the two implementations above follow.
    let succeeded =
        unsafe { GetFileInformationByHandleEx(file.as_raw_handle(), T::CLASS, buffer, size) };
    if succeeded != 0 {
        return Ok(Some(info.0));
    }
    let error = io::Error::last_os_error();
    match error.raw_os_error() {
        Some(code) if UNSUPPORTED_ERRORS.contains(&code) => Ok(None),
        _ => Err(error),
    }
}
