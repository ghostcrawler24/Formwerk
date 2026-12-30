//! The Model Branch each view stands on (#585): a JSON file in the user-local folder, not in
//! the project, so the project does not change and every user keeps their own choice.
//!
//! The file holds per project folder the branches each view stands on, by the ID of its View,
//! in the order they were opened; the 3D view, which has no record, has the key `3d`. A view
//! can stand on several branches, each in a tab of its own. While a Storey has no View yet, the ID
//! of the Storey stands for it; once the migration gave it one (#579), the entry moves there:
//!
//! ```json
//! {
//!   "viewBranches": {
//!     "C:\\Projekte\\Musterhaus": {
//!       "3d": ["variante"],
//!       "view-001": ["variante", "skizze"]
//!     }
//!   }
//! }
//! ```
//!
//! A branch that no longer exists is dropped from the file without a word. A View that is not
//! in the project keeps its entry: another branch may hold it, and an undo may bring it back.
//! Like the list of recently used projects, the file is a convenience: one that cannot be read
//! gives no choices, and one that cannot be written does not stop anything.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::Orchestrator;

/// Name of the file in the user-local folder.
const VIEW_BRANCHES_FILE: &str = "view-branches.json";

/// The branches of each view of one project, by the ID of its View.
type ViewBranches = BTreeMap<String, Vec<String>>;

#[derive(Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ViewBranchesFile {
    view_branches: BTreeMap<PathBuf, ViewBranches>,
}

impl Orchestrator {
    /// The branches the views of the open project stand on, only those that still exist; none
    /// without an open project.
    pub fn view_branches(&self) -> BTreeMap<String, Vec<String>> {
        let Ok(existing) = self.branches() else {
            return ViewBranches::new();
        };
        self.change_view_branches(|views| {
            for branches in views.values_mut() {
                branches.retain(|name| existing.iter().any(|branch| branch.name == *name));
            }
        })
    }

    /// Keeps that the view `view_id` of the open project stands on the branch `branch`.
    pub fn remember_view_branch(&mut self, view_id: &str, branch: &str) {
        self.change_view_branches(|views| {
            let branches = views.entry(view_id.to_string()).or_default();
            if !branches.iter().any(|name| name == branch) {
                branches.push(branch.to_string());
            }
        });
    }

    /// Drops that the view `view_id` of the open project stands on the branch `branch`: its tab
    /// is closed.
    pub fn forget_view_branch(&mut self, view_id: &str, branch: &str) {
        self.change_view_branches(|views| {
            if let Some(branches) = views.get_mut(view_id) {
                branches.retain(|name| name != branch);
            }
        });
    }

    /// Moves what was kept under the ID of a Storey to its floor plan View, which it has since the
    /// migration (#579), beside what is kept there.
    pub(crate) fn move_view_branches_to_views(&self) {
        let Ok(project) = self.current_project() else {
            return;
        };
        let snapshot = &project.snapshot;
        self.change_view_branches(|views| {
            for storey in snapshot.storeys() {
                let Some(view) = snapshot.floor_plan_view(storey.id()) else {
                    continue;
                };
                for branch in views.remove(storey.id()).unwrap_or_default() {
                    let branches = views.entry(view.id().to_string()).or_default();
                    if !branches.contains(&branch) {
                        branches.push(branch);
                    }
                }
            }
        });
    }

    /// Drops the branch `branch` from every view of the open project: it is deleted, and a new
    /// branch of its name is another one.
    pub(crate) fn forget_branch_of_views(&self, branch: &str) {
        self.change_view_branches(|views| {
            for branches in views.values_mut() {
                branches.retain(|name| name != branch);
            }
        });
    }

    /// Applies `change` to the choices of the open project, writes the file if that changed
    /// them, and returns them; nothing without an open project.
    fn change_view_branches(&self, change: impl FnOnce(&mut ViewBranches)) -> ViewBranches {
        let Ok(project) = self.current_project() else {
            return ViewBranches::new();
        };
        let folder = project.snapshot.root();
        let path = self.user_data_folder.join(VIEW_BRANCHES_FILE);
        let mut file = fs::read_to_string(&path)
            .ok()
            .and_then(|text| serde_json::from_str::<ViewBranchesFile>(&text).ok())
            .unwrap_or_default();
        let before = file.view_branches.get(folder).cloned().unwrap_or_default();
        let mut views = before.clone();
        change(&mut views);
        views.retain(|_, branches| !branches.is_empty());
        if views == before {
            return views;
        }
        if views.is_empty() {
            file.view_branches.remove(folder);
        } else {
            file.view_branches
                .insert(folder.to_path_buf(), views.clone());
        }
        let write = || -> io::Result<()> {
            let mut text = serde_json::to_string_pretty(&file).map_err(io::Error::other)?;
            text.push('\n');
            fs::create_dir_all(&self.user_data_folder)?;
            fs::write(&path, text)
        };
        // A convenience (see the module documentation): the view stays open either way.
        let _ = write();
        views
    }
}
