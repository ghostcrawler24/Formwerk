//! What the file system says of a file without reading it (#630), so exactly that a file with
//! the same [`Stamp`] as when it was read holds the same text.
//!
//! Size and time of the last write do not suffice for that: unpacking and copying keep the time
//! of the original, files Formwerk writes together get the same one, and then two files of the
//! same size may change places. So the stamp also has the time of change, which
//! every write, renaming and setting of the other time moves, and the identity of the file.
//!
//! It is asked of the file itself, not of its folder: Windows keeps size and time in the
//! folder too, but there they stay old after a write through a hard link and while the file is
//! open.

use std::fs::File;
use std::io;
use std::path::Path;
use std::time::{Duration, SystemTime};

/// How long before the look at a file its last change must lie for its stamp to tell the next
/// change: longer than the coarsest time of a file system (2 s with FAT).
const SETTLED: Duration = Duration::from_secs(3);

/// The state of a file at a look, see the module.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Stamp {
    size: u64,
    modified: SystemTime,
    /// `None` where the file system keeps none, e.g. FAT.
    changed: Option<SystemTime>,
    /// The drive and the number of the file on it.
    identity: (u64, u64),
}

impl Stamp {
    /// The stamp of the file at `path`, of a link that of the link itself; `None` if the file
    /// system gives none.
    pub(crate) fn at(path: &Path) -> Option<Self> {
        platform::stamp_at(path).ok()
    }

    /// The stamp of the open file `file`; `None` if the file system gives none.
    pub(crate) fn of(file: &File) -> Option<Self> {
        platform::stamp_of(file).ok()
    }

    /// Whether every change of the file after `now`, a time before the look, gives it another
    /// stamp. Two writes shortly after each other may leave the same time.
    pub(crate) fn is_settled(&self, now: SystemTime) -> bool {
        now.duration_since(self.changed.unwrap_or(self.modified))
            .is_ok_and(|age| age > SETTLED)
    }
}

#[cfg(windows)]
mod platform {
    use std::fs::OpenOptions;
    use std::os::windows::fs::OpenOptionsExt;
    use std::os::windows::io::AsRawHandle;

    use windows_sys::Win32::Storage::FileSystem::{
        BY_HANDLE_FILE_INFORMATION, FILE_BASIC_INFO, FILE_FLAG_OPEN_REPARSE_POINT,
        FILE_READ_ATTRIBUTES, FileBasicInfo, GetFileInformationByHandle,
        GetFileInformationByHandleEx,
    };

    use super::*;

    /// The time of Windows counts 100 ns from 1601, this many before 1970.
    const TICKS_TO_1970: u64 = 116_444_736_000_000_000;
    const TICKS_PER_SECOND: u64 = 10_000_000;

    pub(super) fn stamp_at(path: &Path) -> io::Result<Stamp> {
        // Only to ask of the file, not to read it.
        let file = OpenOptions::new()
            .access_mode(FILE_READ_ATTRIBUTES)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
            .open(path)?;
        stamp_of(&file)
    }

    pub(super) fn stamp_of(file: &File) -> io::Result<Stamp> {
        let handle = file.as_raw_handle();
        let mut information = BY_HANDLE_FILE_INFORMATION::default();
        // SAFETY: `handle` is open as long as `file`, and `information` is what the function
        // fills.
        if unsafe { GetFileInformationByHandle(handle, &mut information) } == 0 {
            return Err(io::Error::last_os_error());
        }
        let mut basic = FILE_BASIC_INFO::default();
        // SAFETY: as above; `FileBasicInfo` fills a `FILE_BASIC_INFO`, whose size is given.
        let filled = unsafe {
            GetFileInformationByHandleEx(
                handle,
                FileBasicInfo,
                (&raw mut basic).cast(),
                size_of::<FILE_BASIC_INFO>() as u32,
            )
        };
        if filled == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(Stamp {
            size: joined(information.nFileSizeHigh, information.nFileSizeLow),
            modified: time(basic.LastWriteTime)
                .ok_or_else(|| io::Error::other("no time of the last write"))?,
            changed: time(basic.ChangeTime),
            identity: (
                information.dwVolumeSerialNumber.into(),
                joined(information.nFileIndexHigh, information.nFileIndexLow),
            ),
        })
    }

    fn joined(high: u32, low: u32) -> u64 {
        (u64::from(high) << 32) | u64::from(low)
    }

    /// The time `ticks`; `None` for 0, with which a file system says that it has none, and for
    /// one before 1970.
    fn time(ticks: i64) -> Option<SystemTime> {
        let ticks = u64::try_from(ticks).ok()?.checked_sub(TICKS_TO_1970)?;
        let nanoseconds = (ticks % TICKS_PER_SECOND) as u32 * 100;
        SystemTime::UNIX_EPOCH.checked_add(Duration::new(ticks / TICKS_PER_SECOND, nanoseconds))
    }
}

#[cfg(unix)]
mod platform {
    use std::fs::{self, Metadata};
    use std::os::unix::fs::MetadataExt;

    use super::*;

    pub(super) fn stamp_at(path: &Path) -> io::Result<Stamp> {
        stamp(&fs::symlink_metadata(path)?)
    }

    pub(super) fn stamp_of(file: &File) -> io::Result<Stamp> {
        stamp(&file.metadata()?)
    }

    fn stamp(metadata: &Metadata) -> io::Result<Stamp> {
        let changed = u64::try_from(metadata.ctime())
            .ok()
            .zip(u32::try_from(metadata.ctime_nsec()).ok())
            .and_then(|(seconds, nanoseconds)| {
                SystemTime::UNIX_EPOCH.checked_add(Duration::new(seconds, nanoseconds))
            });
        Ok(Stamp {
            size: metadata.len(),
            modified: metadata.modified()?,
            changed,
            identity: (metadata.dev(), metadata.ino()),
        })
    }
}
