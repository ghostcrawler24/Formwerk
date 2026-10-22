//! „Transformieren“ on the open project („Drehen“, „Spiegeln“, „Erhöhen“, and copies while
//! moving, rotating, mirroring or raising, „Kopieren“), and a row of copies in one change,
//! „Multiplizieren“, on the common path of every change ([`Orchestrator::apply`] in
//! `changes.rs`).

use project_kernel::ProjectChange;
use serde::Deserialize;

use crate::{ChangeResult, Orchestrator, OrchestratorError};

/// Input of „Transformieren“, as the UI sends it: which components, how, and into how many
/// copies.
#[derive(Debug, Clone, PartialEq, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ObjectTransform {
    /// The 3D Objects to transform, at least one; their Subblocks go along.
    pub entity_ids: Vec<String>,
    /// What happens to them in plan.
    pub transformation: Transformation,
    /// 0 transforms the components themselves; `n` ≥ 1 leaves them and makes `n` copies,
    /// copy `i` with the transformation applied `i` times (a mirroring at most one).
    pub copies: u32,
}

/// A transformation in plan, as the UI sends it, by its `kind`.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize, specta::Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Transformation {
    /// „Verschieben“: by `offset`, `[dx, dy]` in metres, e.g. for a copy while moving.
    Move { offset: [f64; 2] },
    /// „Drehen“: about `centre`, `[x, y]` in metres, by `angle` degrees counter-clockwise.
    Rotate { centre: [f64; 2], angle: f64 },
    /// „Erhöhen“: by `difference` metres up, down if negative; the base offset and the z of
    /// the axis change by it, and every connection stays.
    Raise { difference: f64 },
    /// „Spiegeln“: at the line through the two points of `axis`, `[[x, y]; 2]` in metres,
    /// which must differ; start and end of each axis swap, connections swap along.
    Mirror { axis: [[f64; 2]; 2] },
}

impl Transformation {
    /// The name of its Undo Step and the start of its message when blocked.
    fn names(self) -> (&'static str, &'static str) {
        match self {
            Self::Move { .. } => ("Verschieben", "Die Bauteile wurden nicht verschoben"),
            Self::Rotate { .. } => ("Drehen", "Die Bauteile wurden nicht gedreht"),
            Self::Raise { .. } => ("Erhöhen", "Die Bauteile wurden nicht erhöht"),
            Self::Mirror { .. } => ("Spiegeln", "Die Bauteile wurden nicht gespiegelt"),
        }
    }
}

impl From<Transformation> for project_kernel::Transformation {
    fn from(transformation: Transformation) -> Self {
        match transformation {
            Transformation::Move { offset } => Self::Move { offset },
            Transformation::Rotate { centre, angle } => Self::Rotate { centre, angle },
            Transformation::Raise { difference } => Self::Raise { difference },
            Transformation::Mirror { axis } => Self::Mirror { axis },
        }
    }
}

impl Orchestrator {
    /// Transforms the components `transform.entity_ids` through „Änderung anwenden“ of the
    /// Project Kernel, then reloads the project through the kernel: „Drehen“ turns their axes
    /// about the centre, the arc angle stays, and connections to walls not turned dissolve.
    /// An accepted rotation is the Undo Step „Drehen“; one that changes no file (0°) is none.
    /// „Erhöhen“ changes their base offset and the z of their axes, keeps every connection,
    /// and is the Undo Step „Erhöhen“ („Die Bauteile wurden nicht erhöht: …“ when blocked);
    /// raising by 0 is none.
    /// „Spiegeln“ mirrors their axes at a line and swaps start and end, connections swap
    /// along; it is the Undo Step „Spiegeln“ (blocked: „Die Bauteile wurden nicht
    /// gespiegelt: …“). „Verschieben“ moves them by an offset, like `move_objects`, and is
    /// the Undo Step „Verschieben“.
    ///
    /// With `copies` ≥ 1 the components stay and the kernel writes that many copies of
    /// them, with new IDs and connected among themselves like the originals: the Undo Step
    /// „Kopieren“ (blocked: „Die Bauteile wurden nicht kopiert: …“), whatever the
    /// transformation; each copy is a Change Entry „created“.
    ///
    /// A change the kernel blocks is a result with [`crate::ChangeStatus::Blocked`] and the
    /// message „Die Bauteile wurden nicht gedreht: …“. An error means there is no open
    /// project, an ID names no component with an axis (or a Subblock without its host),
    /// more than one mirrored copy is asked for, or the kernel could not read or write the
    /// project folder.
    pub fn transform_objects(
        &mut self,
        transform: &ObjectTransform,
    ) -> Result<ChangeResult, OrchestratorError> {
        let (step_name, not_done) = if transform.copies > 0 {
            ("Kopieren", "Die Bauteile wurden nicht kopiert")
        } else {
            transform.transformation.names()
        };
        self.apply(&kernel_change(transform), step_name, not_done)
    }

    /// „Multiplizieren“ (#148): a row of `transform.copies` copies of the components in one
    /// change, copy `i` with the transformation applied `i` times, like the copies of
    /// [`Orchestrator::transform_objects`]; the UI has worked out the step and the number of
    /// copies from the method of the dialog (Abstand, Verteilen, Füllen). Accepted, it is the
    /// one Undo Step „Multiplizieren“, whatever the transformation, with a Change Entry
    /// „created“ per copy, so Rückgängig takes the whole row back. Blocked, the message
    /// reads „Die Bauteile wurden nicht multipliziert: …“. No copies are the error
    /// [`OrchestratorError::NoCopies`], and nothing is written; otherwise the errors are those
    /// of `transform_objects`.
    pub fn multiply_objects(
        &mut self,
        transform: &ObjectTransform,
    ) -> Result<ChangeResult, OrchestratorError> {
        if transform.copies == 0 {
            return Err(OrchestratorError::NoCopies);
        }
        self.apply(
            &kernel_change(transform),
            "Multiplizieren",
            "Die Bauteile wurden nicht multipliziert",
        )
    }
}

/// The change „Transformieren“ of the Project Kernel for `transform`.
fn kernel_change(transform: &ObjectTransform) -> ProjectChange {
    ProjectChange::TransformObjects(project_kernel::ObjectTransform {
        entity_ids: transform.entity_ids.clone(),
        transformation: transform.transformation.into(),
        copies: transform.copies,
    })
}
