//! The files of a project folder and what Formwerk knows of them without reading them again:
//! whether the folder still holds the Project Records of a state in memory (#500), and the
//! state it has now, loaded from only the files that changed (#630). After a change of Formwerk
//! the state on disk is the open one, but someone may have edited a file by hand.
//!
//! [`RecordFiles`] remembers of each file it read its [`Stamp`] and the hash of its text. A file
//! that still has the stamp holds this text, so only the others are read: new ones, those
//! Formwerk or someone else wrote since, and those changed so shortly before that another write
//! could have left the same stamp. What it remembers is a fact about a file, not about a state,
//! so nobody has to tell it of a write or of another state. When in doubt a file is read.

use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::hash::{BuildHasher, BuildHasherDefault, DefaultHasher};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::SystemTime;

use crate::file_stamp::Stamp;
use crate::representation::{
    project_relative_path, read_path_error, record_files_in, require_directory,
};
use crate::{ProjectKernelError, ProjectSnapshot};

/// How many threads look at a folder at most: the system answers for more files at a time than
/// one thread asks, but not for any number of them.
const MOST_THREADS: usize = 8;
/// How many files or folders are worth a thread of their own.
const WORTH_A_THREAD: usize = 32;

/// What is known of the record files of a project folder, see the module; at first nothing.
#[derive(Debug, Default)]
pub struct RecordFiles {
    /// The project folder they are in.
    root: PathBuf,
    /// By path relative to `root`.
    read: HashMap<PathBuf, ReadFile>,
}

/// A file as it was read.
#[derive(Debug, Clone, Copy)]
struct ReadFile {
    stamp: Stamp,
    /// [`hash_of`] its text.
    hash: u64,
}

/// The state of a project folder [`RecordFiles::load`] gives.
#[derive(Debug)]
pub struct LoadedRecords {
    snapshot: ProjectSnapshot,
    changed: Vec<PathBuf>,
    files_read: usize,
}

impl LoadedRecords {
    /// The state, the same [`load_project`](crate::load_project) gives.
    pub fn snapshot(&self) -> &ProjectSnapshot {
        &self.snapshot
    }

    pub fn into_snapshot(self) -> ProjectSnapshot {
        self.snapshot
    }

    /// The paths of the Project Records that are not as in the state before: with another text,
    /// new or gone, in their order. All others are the same.
    pub fn changed(&self) -> &[PathBuf] {
        &self.changed
    }

    /// How many files were read for it.
    pub fn files_read(&self) -> usize {
        self.files_read
    }
}

/// A file in the project folder at a look.
struct FoundFile {
    path: PathBuf,
    /// `path` relative to the project folder.
    relative_path: PathBuf,
    /// A link's own stamp says nothing of the file it leads to, so that one is always read.
    is_link: bool,
    /// Asked only of a file that is known, because the stamp of another tells nothing.
    stamp: Option<Stamp>,
}

impl RecordFiles {
    /// The state of the folder of `before` as it is now, exactly as
    /// [`load_project`](crate::load_project) gives it, with what changed since `before`. Files
    /// known to hold the text of their record in `before` are not read; the first time, and
    /// after [`Self::forget`], all are.
    ///
    /// Not noticed is only what a program wrote into a file it still has open; it is as soon as
    /// the program closes the file.
    pub fn load(&mut self, before: &ProjectSnapshot) -> Result<LoadedRecords, ProjectKernelError> {
        let root = before.root();
        require_directory(root)?;
        // Before the first look, so a file changed after it is never taken for settled.
        let now = SystemTime::now();
        let found = self.look_at(root)?;

        let mut texts = Vec::new();
        let mut files_read = 0;
        for file in &found {
            let record = before.record(&file.relative_path);
            if record.is_some_and(|record| self.known_to_hold(file, record.text()) == Some(true)) {
                continue;
            }
            let text = self
                .read(file, now)
                .map_err(read_path_error(root, &file.path))?;
            files_read += 1;
            if record.is_none_or(|record| record.text() != text) {
                texts.push((file.relative_path.clone(), Some(text)));
            }
        }

        let paths: HashSet<&Path> = found
            .iter()
            .map(|file| file.relative_path.as_path())
            .collect();
        self.read.retain(|path, _| paths.contains(path.as_path()));
        let gone = before
            .records()
            .iter()
            .map(|record| record.relative_path())
            .filter(|path| !paths.contains(path));
        texts.extend(gone.map(|path| (path.to_path_buf(), None)));
        texts.sort();

        Ok(LoadedRecords {
            snapshot: before.as_loaded_from(root, &texts),
            changed: texts.into_iter().map(|(path, _)| path).collect(),
            files_read,
        })
    }

    /// The state of the project folder `root` with every file read, whatever is known of them;
    /// [`Self::load`] reads only those changed since then.
    pub fn load_all(
        &mut self,
        root: impl Into<PathBuf>,
    ) -> Result<LoadedRecords, ProjectKernelError> {
        self.forget();
        self.load(&ProjectSnapshot::empty(root))
    }

    /// Whether the folder of `snapshot` holds exactly its Project Records now, by path and
    /// text: then loading it gives this state. `false` also if a file cannot be read; loading
    /// gives the error then. What it does not notice is what [`Self::load`] does not.
    pub fn hold(&mut self, snapshot: &ProjectSnapshot) -> bool {
        // Before the first look, as in `load`.
        let now = SystemTime::now();
        // Each file has a path of its own, so as many files that are all records are all
        // records.
        self.look_at(snapshot.root()).is_ok_and(|found| {
            found.len() == snapshot.record_count()
                && found.iter().all(|file| self.holds(snapshot, file, now))
        })
    }

    /// Forgets every file, so the next [`Self::load`] or [`Self::hold`] reads them all.
    pub fn forget(&mut self) {
        self.read.clear();
    }

    /// Whether `file`, found at a look after `now`, holds the text of its record in `snapshot`.
    fn holds(&mut self, snapshot: &ProjectSnapshot, file: &FoundFile, now: SystemTime) -> bool {
        let Some(record) = snapshot.record(&file.relative_path) else {
            return false;
        };
        self.known_to_hold(file, record.text())
            .unwrap_or_else(|| self.read(file, now).is_ok_and(|text| text == record.text()))
    }

    /// Whether `file` holds `text`, if that is known without reading it.
    fn known_to_hold(&self, file: &FoundFile, text: &str) -> Option<bool> {
        let read = self.read.get(&file.relative_path)?;
        (Some(read.stamp) == file.stamp).then(|| read.hash == hash_of(text))
    }

    /// Reads `file`, and remembers it if it settled before `now`.
    fn read(&mut self, file: &FoundFile, now: SystemTime) -> io::Result<String> {
        let mut open = File::open(&file.path)?;
        // Before reading: a write in between gives the file another stamp than this one.
        let stamp = Stamp::of(&open).filter(|stamp| !file.is_link && stamp.is_settled(now));
        let mut text = String::new();
        open.read_to_string(&mut text)?;
        match stamp {
            Some(stamp) => {
                let hash = hash_of(&text);
                self.read
                    .insert(file.relative_path.clone(), ReadFile { stamp, hash });
            }
            None => {
                self.read.remove(&file.relative_path);
            }
        }
        Ok(text)
    }

    /// The record files in the project folder `root` now, in no particular order. What is known
    /// of the files of another folder is forgotten.
    fn look_at(&mut self, root: &Path) -> Result<Vec<FoundFile>, ProjectKernelError> {
        if self.root != root {
            self.forget();
            self.root = root.to_path_buf();
        }
        let mut found = Vec::new();
        let mut folders = vec![root.to_path_buf()];
        while !folders.is_empty() {
            let contents = in_parallel(&folders, |folder| record_files_in(root, folder));
            folders.clear();
            for content in contents {
                let content = content?;
                folders.extend(content.folders);
                for entry in content.files {
                    let path = entry.path();
                    let file_type = entry.file_type().map_err(read_path_error(root, &path))?;
                    found.push(FoundFile {
                        relative_path: project_relative_path(root, &path),
                        path,
                        is_link: file_type.is_symlink(),
                        stamp: None,
                    });
                }
            }
        }
        let stamps = in_parallel(&found, |file| {
            let is_known = !file.is_link && self.read.contains_key(&file.relative_path);
            is_known.then(|| Stamp::at(&file.path)).flatten()
        });
        for (file, stamp) in found.iter_mut().zip(stamps) {
            file.stamp = stamp;
        }
        Ok(found)
    }
}

/// `work` done for each of `items`, in their order, on several threads if there are many.
fn in_parallel<T: Sync, R: Send>(items: &[T], work: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let threads = thread::available_parallelism()
        .map_or(1, |threads| threads.get())
        .min(MOST_THREADS)
        .min(items.len() / WORTH_A_THREAD);
    if threads < 2 {
        return items.iter().map(work).collect();
    }
    thread::scope(|scope| {
        let work = &work;
        let running: Vec<_> = items
            .chunks(items.len().div_ceil(threads))
            .map(|chunk| scope.spawn(move || chunk.iter().map(work).collect::<Vec<_>>()))
            .collect();
        running
            .into_iter()
            .flat_map(|thread| {
                thread
                    .join()
                    .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
            })
            .collect()
    })
}

fn hash_of(text: &str) -> u64 {
    BuildHasherDefault::<DefaultHasher>::default().hash_one(text)
}
