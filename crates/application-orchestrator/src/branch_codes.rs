//! Branch Codes of the Model Branches (#455, ADR 0019): the code a new branch gets, its
//! suggestion from the name and the check of a code against the branches that are known, and
//! „Kürzel ändern“. The codes live in the Project Record `branch-codes.json`; creating a
//! branch and changing its code each make a commit that touches that one file, so every
//! computer that fetches the branch knows its code.

use std::collections::BTreeMap;
use std::path::Path;

use project_kernel::{
    BRANCH_CODES_RECORD, branch_code_of, branch_codes, branch_codes_text_with, is_branch_code,
    parse_branch_codes, suggest_branch_code,
};
use serde::Serialize;
use version_control::VersionControl;

use crate::branches::MAIN;
use crate::model_commit::version_control_error;
use crate::projects::kernel_error;
use crate::{Orchestrator, OrchestratorError, ProgressAction};

/// The code suggested for a new branch (#455).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct BranchCodeSuggestion {
    /// The suggested code: the initials of the words of the name, or the first two letters of
    /// a single word, with a digit from 2 to 9 if the code is taken.
    pub code: String,
    /// Why the code cannot be used, as [`Orchestrator::check_branch_code`] says; left out if
    /// it can.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(optional)]
    pub message: Option<String>,
}

impl Orchestrator {
    /// The Branch Code of the current branch in the open project, from `branch-codes.json` of
    /// the state that is open; `None` for `main`, for a branch without an entry and for a
    /// project on no branch. This is where the ID scheme *Branch with Code* takes the code
    /// from.
    pub fn current_branch_code(&self) -> Result<Option<String>, OrchestratorError> {
        let project = self.current_project()?;
        let branch = self
            .version_control
            .current_branch(project.snapshot.root())
            .map_err(version_control_error)?;
        Ok(branch.and_then(|branch| branch_code_of(&project.snapshot, &branch)))
    }

    /// The code the dialog „Neuer Branch“ suggests for the branch `name`: see
    /// [`project_kernel::suggest_branch_code`]. A code is taken if the current state, `main`,
    /// a local branch or a branch of the Remote has it, as of the last Fetch.
    pub fn suggest_branch_code(
        &self,
        name: &str,
    ) -> Result<BranchCodeSuggestion, OrchestratorError> {
        let taken = self.known_codes(None)?;
        let code = suggest_branch_code(name, |code| taken.contains_key(code));
        let message = check(&code, &taken);
        Ok(BranchCodeSuggestion { code, message })
    }

    /// Why `code` cannot be the Branch Code of a branch, as a sentence for the dialog: it is
    /// of the wrong form, or another branch has it; `None` if it can. `own_branch` is the
    /// branch whose code is changed, which may keep its own code.
    pub fn check_branch_code(
        &self,
        code: &str,
        own_branch: Option<&str>,
    ) -> Result<Option<String>, OrchestratorError> {
        Ok(check(code, &self.known_codes(own_branch)?))
    }

    /// „Kürzel ändern…“: gives the current branch `name` the code `code` in a commit „Kürzel von
    /// <Name> geändert (<alt> → <neu>)“; the Branch IDs that exist stay as they are. Nothing
    /// happens if the branch has the code already. Only the current branch can change it, and
    /// `main` has none. Answers with the Model Branches after it.
    pub fn set_branch_code(
        &mut self,
        name: &str,
        code: &str,
    ) -> Result<Vec<crate::ModelBranch>, OrchestratorError> {
        let folder = self.current_project()?.snapshot.root().to_path_buf();
        if name == MAIN {
            return Err(branch_code_error(format!(
                "Der Branch „{name}“ hat kein Kürzel."
            )));
        }
        let current = self
            .version_control
            .current_branch(&folder)
            .map_err(version_control_error)?;
        if current.as_deref() != Some(name) {
            return Err(branch_code_error(
                "Das Kürzel lässt sich nur für den aktuellen Branch ändern.".to_string(),
            ));
        }
        if let Some(problem) = self.check_branch_code(code, Some(name))? {
            return Err(branch_code_error(problem));
        }
        let before = branch_code_of(&self.current_project()?.snapshot, name);
        if before.as_deref() == Some(code) {
            return self.branches();
        }
        let title = format!(
            "Kürzel von {name} geändert ({} → {code})",
            before.as_deref().unwrap_or("–")
        );
        self.commit_branch_code(&folder, name, code, &title)?;
        self.load_branch_code(&folder, None)?;
        self.branches()
    }

    /// The code of a new branch: `code` if it is given and fits, the suggestion for `name`
    /// without one. A code that does not fit is an error that says why.
    pub(crate) fn code_for_new_branch(
        &self,
        name: &str,
        code: Option<&str>,
    ) -> Result<String, OrchestratorError> {
        match code {
            Some(code) => match self.check_branch_code(code, None)? {
                Some(problem) => Err(branch_code_error(problem)),
                None => Ok(code.to_string()),
            },
            None => Ok(self.suggest_branch_code(name)?.code),
        }
    }

    /// Writes `code` for `name` into `branch-codes.json` and makes a commit `title` of that
    /// file alone on the current branch; the other Working Changes stay. The open project has to
    /// load again then, e.g. with [`Self::load_branch_code`]. If the commit fails, the file is
    /// as it was.
    pub(crate) fn commit_branch_code(
        &self,
        folder: &Path,
        name: &str,
        code: &str,
        title: &str,
    ) -> Result<(), OrchestratorError> {
        let path = folder.join(BRANCH_CODES_RECORD);
        let before = std::fs::read_to_string(&path).ok();
        let text = codes_text_with(before.as_deref(), name, code)?;
        std::fs::write(&path, text).map_err(|error| file_error(&path, &error))?;
        let committed = self
            .version_control
            .commit_file(folder, &format!("{title}\n"), BRANCH_CODES_RECORD)
            .map_err(version_control_error);
        if let Err(error) = committed {
            let _ = match &before {
                Some(before) => std::fs::write(&path, before),
                None => std::fs::remove_file(&path),
            };
            return Err(error);
        }
        Ok(())
    }

    /// Loads the open project again from `folder` after [`Self::commit_branch_code`], with its
    /// Undo Steps; its components are the progress of `action`, if it is one.
    pub(crate) fn load_branch_code(
        &mut self,
        folder: &Path,
        action: Option<ProgressAction>,
    ) -> Result<(), OrchestratorError> {
        let snapshot = self
            .load_snapshot(folder)
            .map_err(|error| kernel_error(folder, error))?;
        self.open_project = Some(self.load(snapshot, action));
        Ok(())
    }

    /// Puts a branch that was just created and switched to away again, after its first commit
    /// failed: back on `previous`, the branch `name` deleted.
    pub(crate) fn withdraw_new_branch(&self, folder: &Path, previous: Option<&str>, name: &str) {
        if let Some(previous) = previous {
            let _ = self.version_control.switch_branch(folder, previous);
        }
        let _ = self.version_control.delete_branch(folder, name);
    }

    /// The Branch Codes that are known, each with the branch that has it, without the entry
    /// of `own_branch`: those of the state that is open, then those of [`codes_of_branches`].
    fn known_codes(
        &self,
        own_branch: Option<&str>,
    ) -> Result<BTreeMap<String, String>, OrchestratorError> {
        let project = self.current_project()?;
        let folder = project.snapshot.root();
        let mut taken = BTreeMap::new();
        let mut note = |codes: BTreeMap<String, String>| {
            for (branch, code) in codes {
                if Some(branch.as_str()) != own_branch {
                    taken.entry(code).or_insert(branch);
                }
            }
        };
        note(branch_codes(&project.snapshot));
        for codes in codes_of_branches(self.version_control.as_ref(), folder)? {
            note(codes);
        }
        Ok(taken)
    }
}

/// The Branch Codes of the last commit of every local branch (`main` among them) and of its
/// Upstream, and of every branch of the Remote as of the last Fetch, one map by branch name
/// per commit: the codes a new code must not take (#455), also when the migration gives
/// codes (#465).
pub(crate) fn codes_of_branches(
    version_control: &dyn VersionControl,
    folder: &Path,
) -> Result<Vec<BTreeMap<String, String>>, OrchestratorError> {
    let mut tips = Vec::new();
    for branch in version_control
        .branches(folder)
        .map_err(version_control_error)?
    {
        let upstream = version_control
            .upstream_commit(folder, &branch.name)
            .map_err(version_control_error)?;
        tips.extend(branch.commit_id.into_iter().chain(upstream));
    }
    tips.extend(
        version_control
            .remote_only_branches(folder)
            .map_err(version_control_error)?
            .into_iter()
            .filter_map(|branch| branch.commit_id),
    );
    tips.iter()
        .map(|tip| codes_at(version_control, folder, tip))
        .collect()
}

/// Why `code` cannot be a Branch Code given the `taken` ones; `None` if it can.
fn check(code: &str, taken: &BTreeMap<String, String>) -> Option<String> {
    if !is_branch_code(code) {
        return Some(invalid_code(code));
    }
    taken
        .get(code)
        .map(|branch| format!("Das Kürzel „{code}“ hat schon der Branch „{branch}“."))
}

/// The Branch Codes in `branch-codes.json` of the commit `commit_id`, by branch name.
pub(crate) fn codes_at(
    version_control: &dyn VersionControl,
    folder: &Path,
    commit_id: &str,
) -> Result<BTreeMap<String, String>, OrchestratorError> {
    Ok(version_control
        .file_at_commit(folder, commit_id, BRANCH_CODES_RECORD)
        .map_err(version_control_error)?
        .map(|text| parse_branch_codes(&text))
        .unwrap_or_default())
}

/// The Branch Code of the branch `name` as its last commit `commit_id` has it; `None` without
/// a commit or an entry.
pub(crate) fn branch_code_at(
    version_control: &dyn VersionControl,
    folder: &Path,
    commit_id: Option<&str>,
    name: &str,
) -> Result<Option<String>, OrchestratorError> {
    let Some(commit_id) = commit_id else {
        return Ok(None);
    };
    Ok(codes_at(version_control, folder, commit_id)?.remove(name))
}

/// Why `code` is of the wrong form for a Branch Code.
pub(crate) fn invalid_code(code: &str) -> String {
    format!(
        "Das Kürzel „{code}“ ist ungültig: erlaubt sind 1 bis 4 Zeichen, Großbuchstaben und Ziffern, mit einem Buchstaben am Anfang."
    )
}

/// `branch-codes.json` (`existing`) with `code` for `name`; an error if the record cannot take
/// the entry.
pub(crate) fn codes_text_with(
    existing: Option<&str>,
    name: &str,
    code: &str,
) -> Result<String, OrchestratorError> {
    branch_codes_text_with(existing, name, code).ok_or_else(|| OrchestratorError::ProjectFile {
        message: format!(
            "{BRANCH_CODES_RECORD} lässt sich nicht ergänzen: Die Datei ist kein Record der Kürzel."
        ),
    })
}

/// A Branch Code refused, `text` says why.
pub(crate) fn branch_code_error(text: String) -> OrchestratorError {
    OrchestratorError::BranchCode { message: text }
}

fn file_error(path: &Path, error: &std::io::Error) -> OrchestratorError {
    OrchestratorError::ProjectFile {
        message: format!("{} ließ sich nicht schreiben: {error}", path.display()),
    }
}
