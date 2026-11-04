//! Kopieren und Einfügen (#325): the Zwischenablage of the app, which the orchestrator keeps
//! for the open project, and „Einfügen“ on the common path of every change
//! ([`Orchestrator::apply`] in `changes.rs`). It is not the clipboard of the system: it holds
//! as long as the project is open, over every change of Storey, and ends when a project is
//! opened or closed.

use project_kernel::{Clipboard, ProjectChange};

use crate::projects::kernel_error;
use crate::{ChangeResult, Orchestrator, OrchestratorError};

impl Orchestrator {
    /// „Kopieren“: the 3D Objects `entity_ids` of the open project, with the windows and doors
    /// in them, go into the Zwischenablage as they are now, instead of what it held. It writes
    /// nothing and is no Undo Step. An error means there is no open project or the kernel
    /// cannot take what `entity_ids` names (none, an unknown ID, a Subblock without its host, a
    /// component without a Base Storey: „invalid change: …“); the Zwischenablage then stays.
    pub fn copy_to_clipboard(&mut self, entity_ids: &[String]) -> Result<(), OrchestratorError> {
        let project = self.current_project()?;
        let clipboard = Clipboard::copy(&project.snapshot, entity_ids)
            .map_err(|error| kernel_error(project.snapshot.root(), error))?;
        self.clipboard = Some(clipboard);
        Ok(())
    }

    /// „Einfügen“: copies of what the Zwischenablage holds on the Storey `storey` of the open
    /// project, through „Änderung anwenden“ of the Project Kernel, as with „Auf Geschoss
    /// kopieren“: at the same place in plan with the same offset from the Storey, so on the
    /// Storey they were copied from they lie on their originals; new IDs, connected only
    /// among themselves. An accepted change is the Undo Step „Einfügen“, whose created Change
    /// Entries name the copies; the Zwischenablage stays for the next „Einfügen“.
    ///
    /// A change the kernel blocks is a result with [`crate::ChangeStatus::Blocked`] („Die
    /// Bauteile wurden nicht eingefügt: …“, e.g. for a copy on a locked Layer). An error means
    /// there is no open project, the Zwischenablage is empty („Die Zwischenablage ist
    /// leer.“), the kernel cannot take the Storey („invalid change: there is no Storey …“),
    /// or it could not read or write the project folder.
    pub fn paste_from_clipboard(
        &mut self,
        storey: &str,
    ) -> Result<ChangeResult, OrchestratorError> {
        self.current_project()?;
        let clipboard = self
            .clipboard
            .clone()
            .ok_or(OrchestratorError::EmptyClipboard)?;
        self.apply(&ProjectChange::Paste {
            clipboard,
            storey: storey.to_string(),
        })
    }
}
