//! Recently used projects: a JSON file in the user-local folder, not in a project, so it
//! never lands in Git and every user keeps their own list.
//!
//! The file holds the folder, name and time of last opening per project, newest first, at
//! most [`MAX_RECENT_PROJECTS`] entries and every folder once:
//!
//! ```json
//! {
//!   "recentProjects": [
//!     {
//!       "folder": "C:\\Projekte\\Musterhaus",
//!       "name": "Musterhaus",
//!       "lastOpened": "2026-10-18T09:30:00Z"
//!     }
//!   ]
//! }
//! ```
//!
//! The list is a convenience: a file that cannot be read gives an empty list, and a list
//! that cannot be written does not stop a project from opening.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde::{Deserialize, Serialize};

use crate::Orchestrator;
use crate::calendar::rfc3339_utc;

/// Name of the file in the user-local folder.
const RECENT_PROJECTS_FILE: &str = "recent-projects.json";

/// Longest list of recently used projects.
const MAX_RECENT_PROJECTS: usize = 10;

/// A recently used project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct RecentProject {
    /// The project folder.
    pub folder: PathBuf,
    /// Project name when it was last opened.
    pub name: String,
    /// When the project was last opened or created, in UTC as RFC 3339, e.g.
    /// `2026-10-18T09:30:00Z`.
    pub last_opened: String,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RecentProjectsFile {
    recent_projects: Vec<RecentProject>,
}

impl Orchestrator {
    /// The recently used projects, the last opened first. An unreadable or missing file
    /// gives an empty list.
    pub fn recent_projects(&self) -> Vec<RecentProject> {
        fs::read_to_string(self.recent_projects_file())
            .ok()
            .and_then(|text| serde_json::from_str::<RecentProjectsFile>(&text).ok())
            .map(|file| file.recent_projects)
            .unwrap_or_default()
    }

    /// Puts the project in `folder` at the top of the list, opened now.
    pub(crate) fn remember_project(&self, folder: &Path, name: &str) {
        let mut entries = self.recent_projects();
        entries.retain(|entry| entry.folder != folder);
        entries.insert(
            0,
            RecentProject {
                folder: folder.to_path_buf(),
                name: name.to_string(),
                last_opened: rfc3339_utc(SystemTime::now()),
            },
        );
        entries.truncate(MAX_RECENT_PROJECTS);
        self.write_recent_projects(entries);
    }

    /// Removes the project in `folder` from the list.
    pub(crate) fn forget_project(&self, folder: &Path) {
        let mut entries = self.recent_projects();
        let count = entries.len();
        entries.retain(|entry| entry.folder != folder);
        if entries.len() != count {
            self.write_recent_projects(entries);
        }
    }

    fn recent_projects_file(&self) -> PathBuf {
        self.user_data_folder.join(RECENT_PROJECTS_FILE)
    }

    fn write_recent_projects(&self, recent_projects: Vec<RecentProject>) {
        let write = || -> io::Result<()> {
            let mut text = serde_json::to_string_pretty(&RecentProjectsFile { recent_projects })
                .map_err(io::Error::other)?;
            text.push('\n');
            fs::create_dir_all(&self.user_data_folder)?;
            fs::write(self.recent_projects_file(), text)
        };
        // The list is a convenience (see the module documentation): the project the user
        // created or opened stays open, even if its entry is lost.
        let _ = write();
    }
}
