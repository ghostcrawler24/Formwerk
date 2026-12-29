//! Whether the project folder still holds the Project Records of a state in memory (#500),
//! without loading it: the Working Changes and a Model Commit need the state on disk, which
//! after a change of Formwerk is the open one, but someone may have edited a file by hand.
//!
//! [`RecordFiles`] remembers of each file it read its size, its time of change and the hash of
//! its text. A file that still has both holds this text, so only the others are read: new
//! ones, those Formwerk or someone else wrote since, and those changed so shortly before that
//! another write could have left the same time. What it remembers is a fact about a file, not
//! about a state, so nobody has to tell it of a write or of another state.

use std::collections::HashMap;
use std::fs;
use std::hash::{BuildHasher, BuildHasherDefault, DefaultHasher};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use crate::ProjectSnapshot;
use crate::representation::{project_relative_path, visit_record_files};

/// How long before the look at a file its last change must lie for its time to tell the next
/// change: longer than the coarsest time of a file system (2 s with FAT).
const SETTLED: Duration = Duration::from_secs(3);

/// What is known of the record files of a project folder, see the module; at first nothing.
#[derive(Debug, Default)]
pub struct RecordFiles {
    /// By path relative to the project folder.
    read: HashMap<PathBuf, ReadFile>,
}

/// A file as it was read.
#[derive(Debug)]
struct ReadFile {
    stamp: Stamp,
    /// [`hash_of`] its bytes.
    hash: u64,
}

/// What the file system says of a file without opening it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Stamp {
    size: u64,
    modified: SystemTime,
}

impl RecordFiles {
    /// Whether the folder of `snapshot` holds exactly its Project Records now, by path and
    /// text: then loading it gives this state. `false` also if a file cannot be read; loading
    /// gives the error then.
    ///
    /// Not noticed is only an edit that leaves size and time of change of a file as they were,
    /// e.g. by a tool that sets the time back; [`Self::forget`] before makes sure.
    pub fn hold(&mut self, snapshot: &ProjectSnapshot) -> bool {
        let root = snapshot.root();
        // Before the first look, so a file changed after it is never taken for settled.
        let now = SystemTime::now();
        let mut files = Vec::with_capacity(snapshot.record_count());
        let visited = visit_record_files(root, root, &mut |path, entry| {
            files.push((path.to_path_buf(), stamp_of(entry)));
            Ok(())
        });
        // Each file has a path of its own, so as many files that are all records are all
        // records.
        visited.is_ok()
            && files.len() == snapshot.record_count()
            && files
                .iter()
                .all(|(path, stamp)| self.holds(snapshot, path, *stamp, now))
    }

    /// Forgets every file, so the next [`Self::hold`] reads them all.
    pub fn forget(&mut self) {
        self.read.clear();
    }

    /// Whether the file `path`, with `stamp` at a look after `now`, holds the text of its
    /// record in `snapshot`.
    fn holds(
        &mut self,
        snapshot: &ProjectSnapshot,
        path: &Path,
        stamp: Option<Stamp>,
        now: SystemTime,
    ) -> bool {
        let relative_path = project_relative_path(snapshot.root(), path);
        let Some(record) = snapshot.record(&relative_path) else {
            return false;
        };
        let text = record.text().as_bytes();
        if let Some(read) = self.read.get(&relative_path)
            && Some(read.stamp) == stamp
        {
            return read.hash == hash_of(text);
        }
        // Read after the look: a write in between gives the file another stamp than this one.
        let Ok(bytes) = fs::read(path) else {
            return false;
        };
        if let Some(stamp) = stamp.filter(|stamp| stamp.is_settled(now)) {
            let hash = hash_of(&bytes);
            self.read.insert(relative_path, ReadFile { stamp, hash });
        }
        bytes == text
    }
}

impl Stamp {
    fn is_settled(&self, now: SystemTime) -> bool {
        now.duration_since(self.modified)
            .is_ok_and(|age| age > SETTLED)
    }
}

/// The stamp of the file `entry`; `None` for a link, whose own stamp says nothing of the file
/// it leads to, and where the file system gives none. Such a file is always read.
fn stamp_of(entry: &fs::DirEntry) -> Option<Stamp> {
    let metadata = entry.metadata().ok().filter(fs::Metadata::is_file)?;
    Some(Stamp {
        size: metadata.len(),
        modified: metadata.modified().ok()?,
    })
}

fn hash_of(bytes: &[u8]) -> u64 {
    BuildHasherDefault::<DefaultHasher>::default().hash_one(bytes)
}
