//! Typwerte (#345) on the open project: „In Typ übernehmen“, „Auf Typ zurücksetzen“ and
//! „Als Typ speichern“ of a window or door, each on the common path of every change
//! ([`Orchestrator::apply`] in `changes.rs`); which values a window overrides says
//! [`Orchestrator::object_parameters`].

use project_kernel::ProjectChange;
use serde::Deserialize;

use crate::{ChangeResult, Orchestrator, OrchestratorError};

/// A value of the type of a window or door, as the UI sends it.
#[derive(Debug, Clone, PartialEq, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct OpeningTypeValue {
    /// ID of the window or door, which has a type.
    pub entity_id: String,
    /// The key of the value in its parameter list, e.g. `frame.depth`.
    pub key: String,
}

/// „Als Typ speichern“ of a window or door, as the UI sends it.
#[derive(Debug, Clone, PartialEq, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct OpeningTypeSave {
    /// ID of the window or door, with or without a type.
    pub entity_id: String,
    /// The name of the new type; its code (Kürzel) is the next free one.
    pub name: String,
}

impl From<&OpeningTypeValue> for project_kernel::OpeningTypeValue {
    fn from(value: &OpeningTypeValue) -> Self {
        Self {
            entity_id: value.entity_id.clone(),
            key: value.key.clone(),
        }
    }
}

impl Orchestrator {
    /// „In Typ übernehmen“: the value `key` of the window or door `entity_id` goes into its
    /// type and leaves its file, through „Änderung anwenden“ of the Project Kernel; every
    /// window of the type that does not override the value gets it. One change of the file of
    /// the types and of the window, one Undo Step, a Change Entry for the window and one for
    /// the type.
    ///
    /// An error means there is no open project, the ID names no window or door or one without
    /// a type, the key is no value of a type, the value does not apply to the type, or the
    /// kernel could not read or write the project folder.
    pub fn take_into_type(
        &mut self,
        value: &OpeningTypeValue,
    ) -> Result<ChangeResult, OrchestratorError> {
        self.apply(&ProjectChange::TakeIntoType(value.into()))
    }

    /// „Auf Typ zurücksetzen“: the value `key` of the window or door `entity_id` leaves its
    /// file, so that it reads the value of its type again; one Undo Step, a Change Entry for
    /// the window. Errors as for [`Orchestrator::take_into_type`].
    pub fn reset_to_type(
        &mut self,
        value: &OpeningTypeValue,
    ) -> Result<ChangeResult, OrchestratorError> {
        self.apply(&ProjectChange::ResetToType(value.into()))
    }

    /// „Als Typ speichern“: a new Window or Door Type named `name` with the next code, of the
    /// values of the window or door `entity_id`, which then names it and loses them; one Undo
    /// Step, a Change Entry for the window and one for the new type. An error means there is
    /// no open project, the ID names no window or door, or the kernel could not read or write
    /// the project folder.
    pub fn save_as_type(
        &mut self,
        save: &OpeningTypeSave,
    ) -> Result<ChangeResult, OrchestratorError> {
        self.apply(&ProjectChange::SaveAsType(
            project_kernel::OpeningTypeSave {
                entity_id: save.entity_id.clone(),
                name: save.name.clone(),
            },
        ))
    }
}
