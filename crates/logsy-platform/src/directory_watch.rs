//! Directory change notifications through Win32 `ReadDirectoryChangesW`
//!.
//!
//! Safe Rust is not enough here: the standard library has no file-system
//! notification API, and no safe crate is allowed for it (`notify` was
//! not adopted), so this module calls Win32 through `windows-sys`. The two
//! calls that need `unsafe` are `ReadDirectoryChangesW` (which writes into
//! a buffer this module owns) and `CancelSynchronousIo` (which interrupts
//! the watcher's own blocked call when it stops). Opening the folder uses
//! the standard library, and the notification records are parsed with
//! safe code. Every block states why it is sound.
#![allow(unsafe_code)]

use std::ffi::OsString;
use std::fs::{File, OpenOptions};
use std::io;
use std::os::windows::ffi::OsStringExt;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{SyncSender, TrySendError};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use windows_sys::Win32::Storage::FileSystem::{
    FILE_FLAG_BACKUP_SEMANTICS, FILE_LIST_DIRECTORY, FILE_NOTIFY_CHANGE_FILE_NAME,
    FILE_NOTIFY_CHANGE_LAST_WRITE, FILE_NOTIFY_CHANGE_SIZE, ReadDirectoryChangesW,
};
use windows_sys::Win32::System::IO::CancelSynchronousIo;

/// `FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE`, so watching a
/// folder never stops writers from creating, renaming or deleting in it.
const SHARE_READ_WRITE_DELETE: u32 = 0x1 | 0x2 | 0x4;

/// `ERROR_OPERATION_ABORTED`: the blocked call was cancelled by `stop`.
const ERROR_OPERATION_ABORTED: i32 = 995;

/// `ERROR_NOTIFY_ENUM_DIR`: Windows could not record every change, and the
/// caller must look at the folder itself.
const ERROR_NOTIFY_ENUM_DIR: i32 = 1022;

/// Notification buffer, in 32-bit words (64 KiB): the largest size Windows
/// accepts for network folders. Changes beyond it in one burst are reported
/// as an overflow, never lost silently.
const BUFFER_WORDS: usize = 16 * 1024;

/// How many times, and how often, `stop` interrupts the watcher thread
/// before giving up: 100 × 10 ms bounds a stop to about one second.
const STOP_ATTEMPTS: u32 = 100;
const STOP_RETRY: Duration = Duration::from_millis(10);

/// How often the watcher retries a report that does not fit in the full
/// channel. Provisional: short enough that a report follows the receiver
/// within a frame, long enough that a stalled receiver costs no measurable
/// CPU. It must stay below the time `stop` waits, which sees the stop flag
/// only between retries.
const ROOM_RETRY: Duration = Duration::from_millis(10);
const _: () = assert!(ROOM_RETRY.as_nanos() < STOP_RETRY.as_nanos() * STOP_ATTEMPTS as u128);

/// What a [`DirectoryWatcher`] reports.
#[derive(Debug)]
pub enum DirectoryChange {
    /// A file in the folder was created, deleted, renamed, written or
    /// resized: its name, relative to the folder.
    Changed(OsString),
    /// Changes were lost (the notification buffer or the channel was
    /// full, or Windows could not record them all): anything in the folder
    /// may have changed.
    Overflow,
    /// Watching failed and has stopped, for example because the folder was
    /// deleted or its share disconnected.
    Failed(io::Error),
}

/// Watches one folder for changes on a background thread and sends them
/// over a bounded channel (ADR 0002).
///
/// Notifications are hints for `logsy_io::SourceMonitor`: they make a
/// source due at once, and polling still reconciles anything they miss.
/// When the channel is full, the change is dropped and the watcher stops
/// asking Windows for changes until there is room for an
/// [`DirectoryChange::Overflow`], so the receiver reconciles every source.
/// Windows keeps recording changes meanwhile, and too many of them become
/// one more overflow. The wait checks the stop flag every few milliseconds,
/// so stopping is not delayed. The thread ends when the watcher stops or
/// the receiver is dropped.
///
/// Dropping the watcher stops it as [`DirectoryWatcher::stop`] does, but
/// discards the outcome: a thread that could not be interrupted is then not
/// reported, and ends at the next change in the folder.
#[derive(Debug)]
pub struct DirectoryWatcher {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl DirectoryWatcher {
    /// Starts watching `folder` (not its subfolders) and sending changes to
    /// `sender`.
    ///
    /// # Errors
    ///
    /// Returns the operating system error if the folder cannot be opened
    /// for listing, or the thread cannot be started.
    pub fn start(folder: &Path, sender: SyncSender<DirectoryChange>) -> io::Result<Self> {
        let directory = OpenOptions::new()
            .access_mode(FILE_LIST_DIRECTORY)
            .share_mode(SHARE_READ_WRITE_DELETE)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
            .open(folder)?;
        let stop = Arc::new(AtomicBool::new(false));
        let thread = thread::Builder::new()
            .name("logsy-directory-watch".to_owned())
            .spawn({
                let stop = Arc::clone(&stop);
                move || watch(&directory, &sender, &stop)
            })?;
        Ok(Self {
            stop,
            thread: Some(thread),
        })
    }

    /// Stops watching and waits for the thread to end.
    ///
    /// # Errors
    ///
    /// Returns [`io::ErrorKind::TimedOut`] if the thread is still blocked
    /// after about one second of interruptions (it then ends at the next
    /// change in the folder), and the error of a thread that panicked.
    pub fn stop(mut self) -> io::Result<()> {
        self.shut_down()
    }

    fn shut_down(&mut self) -> io::Result<()> {
        let Some(thread) = self.thread.take() else {
            return Ok(());
        };
        self.stop.store(true, Ordering::Release);
        for _ in 0..STOP_ATTEMPTS {
            if thread.is_finished() {
                return thread
                    .join()
                    .map_err(|_| io::Error::other("the directory watcher thread panicked"));
            }
            // SAFETY: `thread` is a live `JoinHandle`, so its raw handle is
            // a valid thread handle for the duration of the call, also when
            // the thread has just ended; the thread has not been joined.
            // The call needs THREAD_TERMINATE access, which the handle has
            // because the standard library created the thread, and such a
            // handle has all access rights. Cancelling only interrupts that
            // thread's pending synchronous I/O, which is the watcher's own
            // `ReadDirectoryChangesW` call; it writes to no Rust memory.
            // The interrupted call returns `ERROR_OPERATION_ABORTED`, or
            // finishes normally, or fails otherwise; in each case it has
            // returned before the thread touches its buffer again, and the
            // loop ends because `stop` is set. The result is ignored: when
            // no I/O is pending yet, the thread sees `stop` before its next
            // call.
            unsafe {
                CancelSynchronousIo(thread.as_raw_handle());
            }
            thread::sleep(STOP_RETRY);
        }
        Err(io::Error::new(
            io::ErrorKind::TimedOut,
            "the directory watcher did not stop within one second",
        ))
    }
}

impl Drop for DirectoryWatcher {
    fn drop(&mut self) {
        // Dropping must not panic; a watcher that did not stop is reported
        // by `stop`, which callers use when they need the outcome.
        let _ = self.shut_down();
    }
}

/// The watcher thread: waits for changes and sends them until stopped.
fn watch(directory: &File, sender: &SyncSender<DirectoryChange>, stop: &AtomicBool) {
    let mut buffer = vec![0_u32; BUFFER_WORDS];
    while !stop.load(Ordering::Acquire) {
        let mut returned: u32 = 0;
        // The buffer is 64 KiB; the length fits in 32 bits.
        let length = (buffer.len() * size_of::<u32>()) as u32;
        // SAFETY: `directory` is an open folder handle with
        // FILE_LIST_DIRECTORY access, valid for the call because it is
        // borrowed. `buffer` is a live, writable allocation of exactly
        // `length` bytes, aligned to 4 bytes as the call requires (it holds
        // `u32`s), and the call writes at most `length` bytes into it.
        // `returned` is a live `u32`. The call is synchronous: the handle
        // was opened without FILE_FLAG_OVERLAPPED, and no OVERLAPPED or
        // completion routine is passed, so nothing refers to the buffer
        // after it returns.
        let succeeded = unsafe {
            ReadDirectoryChangesW(
                directory.as_raw_handle(),
                buffer.as_mut_ptr().cast(),
                length,
                0,
                FILE_NOTIFY_CHANGE_FILE_NAME
                    | FILE_NOTIFY_CHANGE_SIZE
                    | FILE_NOTIFY_CHANGE_LAST_WRITE,
                &mut returned,
                std::ptr::null_mut(),
                None,
            )
        };
        let changes = if succeeded == 0 {
            match report_of(io::Error::last_os_error()) {
                None => return,
                Some(DirectoryChange::Overflow) => None,
                Some(report) => {
                    // Nothing is left to do, so waiting for room costs nothing.
                    send_when_room(sender, report, stop);
                    return;
                }
            }
        } else if returned == 0 {
            // Windows reports a full buffer as success with no records.
            None
        } else {
            let bytes: Vec<u8> = buffer
                .iter()
                .flat_map(|word| word.to_ne_bytes())
                .take(returned as usize)
                .collect();
            parse_notifications(&bytes)
        };
        let mut overflowed = changes.is_none();
        for name in changes.into_iter().flatten() {
            match sender.try_send(DirectoryChange::Changed(name)) {
                Ok(()) => {}
                Err(TrySendError::Full(_)) => overflowed = true,
                Err(TrySendError::Disconnected(_)) => return,
            }
        }
        if overflowed && !send_when_room(sender, DirectoryChange::Overflow, stop) {
            return;
        }
    }
}

/// What a failed call to Windows means for the receiver: nothing when
/// `stop` cancelled it, an overflow when changes were lost (the watcher
/// goes on), otherwise a failure that ends the watcher.
fn report_of(error: io::Error) -> Option<DirectoryChange> {
    match error.raw_os_error() {
        Some(ERROR_OPERATION_ABORTED) => None,
        Some(ERROR_NOTIFY_ENUM_DIR) => Some(DirectoryChange::Overflow),
        _ => Some(DirectoryChange::Failed(error)),
    }
}

/// Sends `change`, retrying while the channel is full. Returns `false` if
/// the watcher was stopped or the receiver is gone: the thread should end.
///
/// It never uses the blocking `send`, which `stop` could not interrupt.
fn send_when_room(
    sender: &SyncSender<DirectoryChange>,
    mut change: DirectoryChange,
    stop: &AtomicBool,
) -> bool {
    loop {
        match sender.try_send(change) {
            Ok(()) => return true,
            Err(TrySendError::Disconnected(_)) => return false,
            Err(TrySendError::Full(unsent)) => change = unsent,
        }
        if stop.load(Ordering::Acquire) {
            return false;
        }
        thread::sleep(ROOM_RETRY);
    }
}

/// The file names in a buffer of `FILE_NOTIFY_INFORMATION` records, or
/// `None` if the records are malformed (then anything may have changed).
///
/// Each record is: offset of the next record (0 for the last), action, name
/// length in bytes, then the name in UTF-16, all little-endian.
fn parse_notifications(bytes: &[u8]) -> Option<Vec<OsString>> {
    let word = |at: usize| -> Option<usize> {
        let field = bytes.get(at..at.checked_add(4)?)?;
        Some(u32::from_le_bytes(field.try_into().ok()?) as usize)
    };
    let mut names = Vec::new();
    let mut offset = 0_usize;
    loop {
        let next = word(offset)?;
        let name_len = word(offset.checked_add(8)?)?;
        let start = offset.checked_add(12)?;
        let name = bytes.get(start..start.checked_add(name_len)?)?;
        let (pairs, _) = name.as_chunks::<2>();
        let units: Vec<u16> = pairs.iter().map(|pair| u16::from_le_bytes(*pair)).collect();
        names.push(OsString::from_wide(&units));
        if next == 0 {
            return Some(names);
        }
        offset = offset.checked_add(next)?;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(next: u32, action: u32, name: &str) -> Vec<u8> {
        let units: Vec<u8> = name.encode_utf16().flat_map(u16::to_le_bytes).collect();
        let mut bytes = Vec::new();
        bytes.extend(next.to_le_bytes());
        bytes.extend(action.to_le_bytes());
        bytes.extend((units.len() as u32).to_le_bytes());
        bytes.extend(units);
        while bytes.len() % 4 != 0 {
            bytes.push(0);
        }
        bytes
    }

    #[test]
    fn error_codes_are_reported_by_their_meaning() {
        let report = |code| report_of(io::Error::from_raw_os_error(code));

        assert!(report(995).is_none(), "a cancelled call is no failure");
        assert!(
            matches!(report(1022), Some(DirectoryChange::Overflow)),
            "ERROR_NOTIFY_ENUM_DIR means changes were lost"
        );
        assert!(
            matches!(
                report(5),
                Some(DirectoryChange::Failed(error)) if error.raw_os_error() == Some(5)
            ),
            "any other error ends the watcher"
        );
    }

    #[test]
    fn records_are_parsed_in_order() {
        let first_len = record(0, 1, "x").len() as u32;
        let mut bytes = record(first_len, 1, "x");
        bytes.extend(record(0, 3, "app.log"));

        let names = parse_notifications(&bytes).expect("valid records");

        assert_eq!(names, [OsString::from("x"), OsString::from("app.log")]);
    }

    #[test]
    fn malformed_records_are_reported_as_unknown() {
        let mut bytes = record(0, 3, "app.log");
        bytes[8..12].copy_from_slice(&1000_u32.to_le_bytes());
        assert_eq!(parse_notifications(&bytes), None, "name runs past the end");

        let mut looping = record(64, 3, "a");
        looping[0..4].copy_from_slice(&64_u32.to_le_bytes());
        assert_eq!(
            parse_notifications(&looping),
            None,
            "next record past the end"
        );
        assert_eq!(parse_notifications(&[]), None);
    }
}
