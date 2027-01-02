//! The merge of two Model Branches per component and parameter, in two steps (ADR 0016,
//! M8): the state model of the prototype P2 (`merge-kernel`).
//!
//! The module is pure: it gets three loaded project states, the common state of both
//! branches (the merge base), the target (the current branch, the Grundbaustein) and the
//! incoming branch, and the names of the branches. It knows neither Git nor the file system.
//! A [`MergeSession`] keeps the user's answers; everything else follows anew from the three
//! states and the answers whenever [`MergeSession::state`] is asked ([`MergeState`]):
//!
//! 1. **Step 1** lists the changes of the target since the common state per component (new,
//!    changed with its parameters, deleted); each is kept or taken back.
//! 2. **Step 2** lists the changes of the incoming branch since the common state, measured
//!    against the target after step 1; each is taken or not.
//! 3. The **result** exists once both steps are done: the records against the common state
//!    (new, changed, deleted, unchanged) and the kernel's [`ValidationReport`] of them.
//!
//! [`MergeSession::finish`] gives the records to write and delete, `id-counters.json` and the
//! file `provenance/merge/<time>-<short id>.json`, with the text of the merge commit; the
//! orchestrator writes them with [`write_merge_outcome`].
//!
//! A component comes up only once its host is decided and drops out with its host (host
//! before subblock). A parameter both branches changed to different values is a
//! contradiction (`conflicts`), answered per parameter „wie Ziel“ or „wie hereinkommend“
//! under the key `<key>|<path>` while the other parameters of the component come along; the
//! entry is taken once every contradiction is answered, and until then it keeps step 2 from
//! being done. When both branches created an entity with the same ID and different records,
//! the merge does not start ([`MergeError::SameNewId`]): a branch gives out Branch IDs, so
//! two branches never create the same new ID (ADR 0019). A 3D Object both have with the same
//! `branchId`, taken over into `main` before (#453), is one component instead: its
//! differences are contradictions; [`base_with_take_overs`] gives the common state its state
//! at the take-over, so that only real contradictions remain. An entity one state has under its
//! Main ID with a `branchId` is recognised by it on the states that still have the Branch ID
//! (#459): before the three-way comparison they get the Main ID too, so it is one component
//! and no pair of „gelöscht“ and „angelegt“. A Freeform from before it was a kind of its own
//! (#553) is recognised in the same way, by the Zuordnungstabelle: whatever state still has it as
//! an Object with a primitive, usually the common state, is read migrated. Only a merge into `main`
//! ([`MergeSession::start_into_main`], a Pull) moves the target's own new Main IDs that the
//! incoming branch gave out for other entities up to the next free numbers instead (#463),
//! after recognising. Finishing a merge into `main`
//! ([`MergeSession::finish_into_main`]) gives each entity of the result with a Branch ID its
//! Main ID; the kernel reads the Main IDs back from the Provenance files
//! ([`read_merge_logs`], [`current_id`]).
//! A deletion against a change is one question at the topmost deleted component
//! (the wall, not every window), and the answer holds for everything in it: the target
//! deleted it and the incoming branch changed or added something in it ([`MergeItemKind::Restore`],
//! „gelöscht lassen“ or „wiederherstellen wie hereinkommend“), or the incoming branch deleted
//! what the target changed or added something in ([`MergeItem::against`], „löschen“ or
//! „behalten“). A wall kept or restored gets its joins from the common state back. A detail of a
//! window or door one side has promoted is compared at its `part`, wherever the other side has
//! its values (`details.rs`, #645). Beside the
//! 3D Objects the merge takes in everything else in the project (`parts.rs`, #370): CAD
//! Attributes and Storeys per entry and field, the Project Settings per field, a Project
//! Record without host (a Comment Thread, #395, a View, #577) per field as an entry without host, the
//! Provenance files united, every other file as a whole.

mod arrival;
mod details;
mod items;
mod moved;
mod outcome;
mod parts;
mod preview;
mod provenance;
mod take_over;
mod three_way;
mod views;

pub(crate) use arrival::main_ids_record;
pub use arrival::{ArrivalInMain, arrive_in_main};
pub(crate) use outcome::records_between;
pub use provenance::{
    IdMove, MainId, MergeLog, MergeLogKind, Renumbering, current_id, read_merge_logs,
    resolve_old_id,
};
pub(crate) use provenance::{ProvenanceStamp, is_merge_log_path, later_ids, merge_log_warnings};
pub(crate) use take_over::take_over_from_branch;
pub use take_over::{TakeOver, base_with_take_overs};

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::component_kind::ComponentKind;
use crate::freeform_migration::{
    freeform_ids, known_freeform_ids, listed_freeform_ids, with_new_ids,
};
use crate::id_counters::ID_COUNTERS_RECORD;
use crate::id_rewrite::{OldId, main_ids_by_branch_id, rename_ids, with_renamed_ids};
use crate::record_diff::{ParameterChange, ParameterState};
use crate::representation::{ProjectSnapshot, object_host_reference};
use crate::validation::ValidationReport;
use crate::writing::write_changed_records;
use crate::{ChangedRecord, ProjectKernelError};

pub use parts::{MergePart, OtherFiles};
pub use preview::{MergeMark, MergePreview, MergeSide};

/// The branches and commits of a merge, for the Provenance file and the merge commit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MergeInfo {
    /// The branch merged into, the current one, e.g. `main`.
    pub target: String,
    /// The branch merged, e.g. `variante`.
    pub source: String,
    /// ID of the common state of both branches.
    pub base_commit: String,
    /// ID of the last commit of the target when the merge started.
    pub target_commit: String,
    /// ID of the last commit of the source.
    pub source_commit: String,
}

/// A merge of the incoming branch into the target with the user's answers so far.
#[derive(Debug, Clone)]
pub struct MergeSession {
    base: Side,
    target: Side,
    incoming: Side,
    /// The target as loaded: the records not merged stay as it has them, and the records to
    /// write are changes against it.
    target_snapshot: ProjectSnapshot,
    info: MergeInfo,
    /// The answers by the key of their entry, `t:<key>` for step 1 and `i:<key>` for step 2.
    answers: BTreeMap<String, MergeAnswer>,
    /// The repairs of the result by component, in the order given; at most one per component.
    fixes: Vec<(String, MergeFix)>,
    /// What the last answer or repair dropped, e.g. a repair whose error is gone.
    notes: Vec<String>,
    /// Everything beside the 3D Objects: CAD Attributes, Storeys, the Project Settings and
    /// the other files (#370).
    parts: parts::Parts,
    /// The own new Main IDs of the target that moved up to the next free number (#463).
    moved: Vec<IdMove>,
    /// The new IDs that the Zuordnungstabelle of neither side lists yet: of old Freeforms (#553),
    /// e.g. of a branch pulled that nobody migrated, and of a `part` that went into that of the
    /// other side (#645). The finish lists them.
    new_ids: Vec<MainId>,
    /// The details of windows and doors a side has promoted (#645).
    details: details::Details,
    /// The target as it lies in the project folder when the start gave it other IDs
    /// (recognised by `branchId`, #459, an old Freeform, #553, or moved up, #463) or Views and
    /// supplied entries it lacked (#579), against which the finish gives the records to write;
    /// `None` when it kept them (then it is `target_snapshot`).
    loaded_target: Option<ProjectSnapshot>,
}

/// The branch whose Views count in a merge.
const MAIN: &str = "main";

/// An answer to an entry of step 1 (keep, revert) or step 2 (take, skip), or to a
/// contradiction of step 2 (target, incoming); the words of the Provenance file are `keep`,
/// `revert`, `take`, `skip`, `target` and `incoming`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MergeAnswer {
    /// „Behalten“: the change of the target stays.
    Keep,
    /// „Zurücknehmen“: the component stands as in the common state again; a new one goes.
    Revert,
    /// „Übernehmen“: the change of the incoming branch comes into the result.
    Take,
    /// „Nicht übernehmen“: the result stays as the target after step 1 has it.
    Skip,
    /// „Wie Ziel“: a contradicting parameter keeps the value of the target.
    Target,
    /// „Wie hereinkommend“: a contradicting parameter takes the value of the incoming branch.
    Incoming,
}

impl MergeAnswer {
    /// The word of the answer in the Provenance file.
    pub fn provenance_word(self) -> &'static str {
        match self {
            Self::Keep => "keep",
            Self::Revert => "revert",
            Self::Take => "take",
            Self::Skip => "skip",
            Self::Target => "target",
            Self::Incoming => "incoming",
        }
    }

    /// The answer as the merge commit lists it, if it is one that changes what a side
    /// brought; „behalten“ and „übernehmen“ are not listed.
    fn commit_word(self) -> Option<&'static str> {
        match self {
            // A contradiction lists its answer per parameter with the branch.
            Self::Keep | Self::Take | Self::Target | Self::Incoming => None,
            Self::Revert => Some("zurückgenommen"),
            Self::Skip => Some("nicht übernommen"),
        }
    }

    fn is_step1(self) -> bool {
        matches!(self, Self::Keep | Self::Revert)
    }

    fn is_per_parameter(self) -> bool {
        matches!(self, Self::Target | Self::Incoming)
    }
}

/// A repair of a component with a Validation Error in the result (#369); the words of the
/// Provenance file are `fit`, `move` and `omit`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MergeFix {
    /// „Einpassen“: the window or door is fitted into its wall („In Wand einpassen“).
    Fit,
    /// „Verschieben…“: the centre of the window or door moves to `center_distance` along its
    /// wall („Abstand entlang der Wand“, in metres).
    Move { center_distance: f64 },
    /// „Weglassen“: the component drops out of the result with its subblocks.
    Omit,
}

impl MergeFix {
    /// The word of the repair in the Provenance file.
    pub fn provenance_word(self) -> &'static str {
        match self {
            Self::Fit => "fit",
            Self::Move { .. } => "move",
            Self::Omit => "omit",
        }
    }

    /// The repair as the merge commit lists it.
    fn commit_word(self) -> &'static str {
        match self {
            Self::Fit => "eingepasst",
            Self::Move { .. } => "verschoben",
            Self::Omit => "weggelassen",
        }
    }

    /// The name of the repair in the UI.
    fn label(self) -> &'static str {
        match self {
            Self::Fit => "Einpassen",
            Self::Move { .. } => "Verschieben",
            Self::Omit => "Weglassen",
        }
    }
}

/// What a side did to a component since the common state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MergeItemKind {
    Created,
    Updated,
    /// Deleted with every subblock deleted with it.
    Deleted,
    /// Deleted by the target, while the incoming branch changed or added something in it
    /// (step 2 only): [`MergeAnswer::Take`] restores it with everything in it as the incoming
    /// branch has it („wiederherstellen“), [`MergeAnswer::Skip`] leaves it deleted („gelöscht
    /// lassen“).
    Restore,
}

/// Where an entry of a step stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MergeItemStatus {
    /// Waiting for an answer.
    Open,
    /// Answered.
    Decided(MergeAnswer),
    /// Comes up only after the entry of its host `blocker` is decided.
    Locked { blocker: String },
    /// Drops out because the entry of its host `host` takes the host away.
    Dropped { host: String },
}

/// An entry of step 1 or step 2: one component a side created, changed or deleted.
#[derive(Debug, Clone, PartialEq)]
pub struct MergeItem {
    key: String,
    kind: MergeItemKind,
    entity_id: String,
    host_id: Option<String>,
    component_kind: ComponentKind,
    shown: Vec<String>,
    /// `shown` and the components that changed only because of this entry (a join of a
    /// partner wall), which belong to its row.
    members: Vec<String>,
    parameter_changes: Vec<ParameterChange>,
    conflicts: Vec<ParameterConflict>,
    against: Vec<String>,
    status: MergeItemStatus,
}

impl MergeItem {
    /// Key of the entry for [`MergeSession::answer`], e.g. `chg:wall-001`, `new:wall-003`,
    /// `del:wall-002`.
    pub fn key(&self) -> &str {
        &self.key
    }

    pub fn kind(&self) -> MergeItemKind {
        self.kind
    }

    /// ID of the component, for a deletion the topmost one deleted.
    pub fn entity_id(&self) -> &str {
        &self.entity_id
    }

    /// ID of the host of a subblock.
    pub fn host_id(&self) -> Option<&str> {
        self.host_id.as_deref()
    }

    pub fn component_kind(&self) -> &ComponentKind {
        &self.component_kind
    }

    /// The components the entry shows: the component, for a deletion every subblock deleted
    /// with it, for a [`MergeItemKind::Restore`] everything restoring brings back.
    pub fn shown(&self) -> &[String] {
        &self.shown
    }

    /// The parameters the side changed since the common state; empty for a new or deleted
    /// component.
    pub fn parameter_changes(&self) -> &[ParameterChange] {
        &self.parameter_changes
    }

    /// The parameters both sides changed to different values (step 2 only), each with its
    /// answer. The entry is decided, as taken, once every one is answered.
    pub fn conflicts(&self) -> &[ParameterConflict] {
        &self.conflicts
    }

    /// A deletion against a change (step 2 only): the components in it the other branch
    /// changed or added, for a deletion of the incoming branch those of the target, for a
    /// [`MergeItemKind::Restore`] those of the incoming branch. Taking the deletion
    /// („löschen“) or leaving it deleted drops them; the entry is never taken by „Alle ohne
    /// Widerspruch übernehmen“.
    pub fn against(&self) -> &[String] {
        &self.against
    }

    pub fn status(&self) -> &MergeItemStatus {
        &self.status
    }

    /// The word of `answer` to the entry in the Provenance file; a deletion against a change
    /// has its own: `restore` or `keepDeleted`, `delete` or `keep`.
    fn provenance_word(&self, answer: MergeAnswer) -> &'static str {
        match (self.kind, answer, self.against.is_empty()) {
            (MergeItemKind::Restore, MergeAnswer::Take, _) => "restore",
            (MergeItemKind::Restore, MergeAnswer::Skip, _) => "keepDeleted",
            (MergeItemKind::Deleted, MergeAnswer::Take, false) => "delete",
            (MergeItemKind::Deleted, MergeAnswer::Skip, false) => "keep",
            _ => answer.provenance_word(),
        }
    }

    /// `answer` to the entry as the merge commit lists it; both answers to a deletion against
    /// a change are listed, as each drops what one branch did.
    fn commit_word(&self, answer: MergeAnswer) -> Option<&'static str> {
        match (self.kind, answer, self.against.is_empty()) {
            (MergeItemKind::Restore, MergeAnswer::Take, _) => Some("wiederhergestellt"),
            (MergeItemKind::Restore, MergeAnswer::Skip, _) => Some("gelöscht gelassen"),
            (MergeItemKind::Deleted, MergeAnswer::Take, false) => Some("gelöscht"),
            (MergeItemKind::Deleted, MergeAnswer::Skip, false) => Some("behalten"),
            _ => answer.commit_word(),
        }
    }

    fn is_decided(&self) -> bool {
        matches!(
            self.status,
            MergeItemStatus::Decided(_) | MergeItemStatus::Dropped { .. }
        )
    }
}

/// A parameter both branches changed since the common state, to different values: a
/// contradiction, „wie Ziel“ or „wie hereinkommend“. Missing (the value of the type) is a
/// value of its own (ADR 0015).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParameterConflict {
    path: String,
    base: ParameterState,
    target: ParameterState,
    incoming: ParameterState,
    /// [`MergeAnswer::Target`] or [`MergeAnswer::Incoming`], once answered.
    answer: Option<MergeAnswer>,
}

impl ParameterConflict {
    pub fn path(&self) -> &str {
        &self.path
    }

    pub fn base(&self) -> &ParameterState {
        &self.base
    }

    pub fn target(&self) -> &ParameterState {
        &self.target
    }

    pub fn incoming(&self) -> &ParameterState {
        &self.incoming
    }

    /// „Wie Ziel“ ([`MergeAnswer::Target`]) or „wie hereinkommend“
    /// ([`MergeAnswer::Incoming`]), `None` while open.
    pub fn answer(&self) -> Option<MergeAnswer> {
        self.answer
    }

    fn takes_incoming(&self) -> bool {
        self.answer == Some(MergeAnswer::Incoming)
    }
}

/// Everything the merge shows, from the three states and the answers.
#[derive(Debug, Clone)]
pub struct MergeState {
    step1: Vec<MergeItem>,
    step2: Vec<MergeItem>,
    result: Option<MergeResult>,
    notes: Vec<String>,
}

impl MergeState {
    /// The entries of step 1, hosts before their subblocks, then by ID.
    pub fn step1(&self) -> &[MergeItem] {
        &self.step1
    }

    /// The entries of step 2, measured against the target after step 1.
    pub fn step2(&self) -> &[MergeItem] {
        &self.step2
    }

    pub fn step1_done(&self) -> bool {
        self.step1.iter().all(MergeItem::is_decided)
    }

    pub fn step2_done(&self) -> bool {
        self.step1_done() && self.step2.iter().all(MergeItem::is_decided)
    }

    /// The result, once both steps are done.
    pub fn result(&self) -> Option<&MergeResult> {
        self.result.as_ref()
    }

    /// What the last answer or repair dropped, e.g. „„Einpassen“ an window-001 entfällt:
    /// window-001 hat im Ergebnis keinen Fehler mehr.“
    pub fn notes(&self) -> &[String] {
        &self.notes
    }
}

/// The result of a merge against the common state, with the kernel's check of it.
#[derive(Debug, Clone)]
pub struct MergeResult {
    entries: Vec<MergeResultEntry>,
    report: ValidationReport,
    /// The records to write against the target, by path.
    records: Vec<ChangedRecord>,
    fixes: Vec<(String, MergeFix)>,
    fixable: Vec<String>,
    /// The files that are no Project Records to write against the target.
    files: Vec<parts::ChangedFile>,
}

impl MergeResult {
    /// Every component a side changed, by ID, as the result has it against the common
    /// state.
    pub fn entries(&self) -> &[MergeResultEntry] {
        &self.entries
    }

    /// The kernel's check of the result with its repairs; an error blocks the finish.
    pub fn report(&self) -> &ValidationReport {
        &self.report
    }

    /// The repairs applied to the result, by component in the order given.
    pub fn fixes(&self) -> &[(String, MergeFix)] {
        &self.fixes
    }

    /// The subblocks with a Validation Error in the result, by ID: each can be fitted, moved
    /// or omitted ([`MergeSession::fix`]).
    pub fn fixable(&self) -> &[String] {
        &self.fixable
    }
}

/// A component in the result against the common state.
#[derive(Debug, Clone, PartialEq)]
pub struct MergeResultEntry {
    entity_id: String,
    component_kind: ComponentKind,
    operation: MergeResultOperation,
    parameter_changes: Vec<ParameterChange>,
}

impl MergeResultEntry {
    pub fn entity_id(&self) -> &str {
        &self.entity_id
    }

    pub fn component_kind(&self) -> &ComponentKind {
        &self.component_kind
    }

    pub fn operation(&self) -> MergeResultOperation {
        self.operation
    }

    /// The parameters of an updated component against the common state.
    pub fn parameter_changes(&self) -> &[ParameterChange] {
        &self.parameter_changes
    }
}

/// What the result makes of a component against the common state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MergeResultOperation {
    Created,
    Updated,
    Deleted,
    /// Changed by a side, but in the end as in the common state.
    Unchanged,
}

/// What finishing a merge writes, and the text of its merge commit.
#[derive(Debug, Clone, PartialEq)]
pub struct MergeOutcome {
    records: Vec<ChangedRecord>,
    /// The files that are no Project Records to write and to delete.
    files: Vec<parts::ChangedFile>,
    commit_message: String,
}

impl MergeOutcome {
    /// The records to write and to delete, by path: the merged components,
    /// `id-counters.json` and the Provenance file of the merge.
    pub fn records(&self) -> &[ChangedRecord] {
        &self.records
    }

    /// „Merge <source> in <target>“, the answers that were not „behalten“ or „übernehmen“,
    /// and the Validation Warnings of the result under `Warnungen:`.
    pub fn commit_message(&self) -> &str {
        &self.commit_message
    }
}

/// Why an answer or the finish of a merge was refused; nothing changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MergeError {
    /// The merge has no entry with this key.
    UnknownEntry { key: String },
    /// An answer of step 2 before step 1 is done.
    StepOneFirst,
    /// The entry waits for the entry of its host, or dropped out with it.
    Locked { entity_id: String, blocker: String },
    /// Step 1 or step 2 is not done yet.
    NotDone,
    /// The result has Validation Errors.
    ResultHasErrors { error_count: usize },
    /// The entry has a contradiction, answered per parameter under `<key>|<path>`.
    AnswerPerParameter { entity_id: String },
    /// A repair of a component without a Validation Error in the result.
    NoErrorToFix { entity_id: String },
    /// The repair does not apply to the component, e.g. fitting what is no window or door.
    Fix { entity_id: String, message: String },
    /// Both branches created an entity with this ID and different records: the merge does
    /// not start (ADR 0019, no renumbering).
    SameNewId { entity_id: String },
}

impl fmt::Display for MergeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownEntry { key } => {
                write!(
                    formatter,
                    "Einen Eintrag „{key}“ gibt es in diesem Merge nicht."
                )
            }
            Self::StepOneFirst => formatter.write_str("Erst Schritt 1 abschließen."),
            Self::Locked { entity_id, blocker } => {
                write!(formatter, "{entity_id} kommt erst nach {blocker}.")
            }
            Self::NotDone => formatter.write_str(
                "Der Merge lässt sich erst abschließen, wenn Schritt 1 und Schritt 2 fertig sind.",
            ),
            Self::ResultHasErrors { error_count } => write!(
                formatter,
                "Das Ergebnis hat {error_count} Fehler; der Merge lässt sich erst abschließen, \
                 wenn sie behoben sind."
            ),
            Self::AnswerPerParameter { entity_id } => write!(
                formatter,
                "{entity_id} hat einen Widerspruch: pro Parameter „wie Ziel“ oder „wie \
                 hereinkommend“ wählen."
            ),
            Self::NoErrorToFix { entity_id } => {
                write!(formatter, "{entity_id} hat im Ergebnis keinen Fehler.")
            }
            Self::Fix { entity_id, message } => {
                write!(
                    formatter,
                    "{entity_id} lässt sich so nicht nachbessern: {message}"
                )
            }
            Self::SameNewId { entity_id } => write!(
                formatter,
                "Der Merge bricht ab: {entity_id} ist auf beiden Seiten neu angelegt, aber \
                 nicht dasselbe Objekt."
            ),
        }
    }
}

impl std::error::Error for MergeError {}

impl MergeSession {
    /// Starts the merge of `incoming` into `target`, both against their common state `base`,
    /// without answers. An entity one of the three states has under its Main ID with a
    /// `branchId` is recognised by it first: the states that still have the Branch ID give it
    /// the Main ID, with its folder or entry and every reference ([`crate::rename_ids`]).
    /// Refused with [`MergeError::SameNewId`] when both created an entity with the same ID and
    /// different records: a 3D Object, a CAD Attribute, a Storey or a Project Record without
    /// host; not a 3D Object both have with the same `branchId` (#453).
    pub fn start(
        base: ProjectSnapshot,
        target: ProjectSnapshot,
        incoming: ProjectSnapshot,
        info: MergeInfo,
    ) -> Result<Self, MergeError> {
        Self::begin([base, target, incoming], info, false)
    }

    /// Starts the merge into `main` like [`MergeSession::start`], where after recognising by
    /// `branchId` the target's own new Main IDs move up (the exception of rule 4, ADR 0019): a
    /// Main ID both the target and the incoming branch created since the common state for
    /// different entities, as when the local `main` has commits of its own that are not pushed
    /// and `origin/main` gave the ID out meanwhile (a Pull). The target's entity gets the next
    /// free number of its prefix, with its folder or entry and every reference to it
    /// ([`crate::rename_ids`]); the incoming one keeps its number. The merge then shows the new
    /// numbers, [`MergeSession::moved`] lists them, and the finish writes them with the
    /// Provenance file (`moved`) and one line each in the merge commit.
    pub fn start_into_main(
        base: ProjectSnapshot,
        target: ProjectSnapshot,
        incoming: ProjectSnapshot,
        info: MergeInfo,
    ) -> Result<Self, MergeError> {
        Self::begin([base, target, incoming], info, true)
    }

    /// The start of both: the old Freeforms with their new IDs (#553), recognising by `branchId`
    /// (#459), one View per Storey (#579), then into `main` moving up the own new Main IDs (#463),
    /// then the three states per component.
    fn begin(
        [base, target, incoming]: [ProjectSnapshot; 3],
        info: MergeInfo,
        into_main: bool,
    ) -> Result<Self, MergeError> {
        let mut target = target;
        let mut loaded_target = None;
        let listed = listed_freeform_ids(&[&target, &incoming]);
        let mut new_ids = freeform_ids(&[&target, &incoming]);
        let mut listed_ids: Vec<MainId> = new_ids
            .iter()
            .filter(|(old, _)| !listed.contains_key(*old))
            .map(|(old, new)| MainId::new(old.clone(), new.clone()))
            .collect();
        // One that both sides deleted needs no new ID.
        for (old, new) in known_freeform_ids(&[&base]) {
            new_ids.entry(old).or_insert(new);
        }
        let base = base.with_changes(&with_new_ids(&base, &new_ids));
        let incoming = incoming.with_changes(&with_new_ids(&incoming, &new_ids));
        let migrated = with_new_ids(&target, &new_ids);
        if !migrated.is_empty() {
            let after = target.with_changes(&migrated);
            loaded_target = Some(std::mem::replace(&mut target, after));
        }
        let main_ids: BTreeMap<String, String> = [&base, &target, &incoming]
            .into_iter()
            .flat_map(main_ids_by_branch_id)
            .collect();
        let base = with_renamed_ids(&base, &main_ids, OldId::AsBranchId);
        let incoming = with_renamed_ids(&incoming, &main_ids, OldId::AsBranchId);
        let recognised = rename_ids(&target, &main_ids, OldId::AsBranchId);
        if !recognised.is_empty() {
            let renamed = target.with_changes(&recognised);
            let before = std::mem::replace(&mut target, renamed);
            loaded_target.get_or_insert(before);
        }
        let keeps = if into_main {
            details::Keeps::Incoming
        } else {
            details::Keeps::Target
        };
        let one_part = details::one_part_each([&base, &target, &incoming], keeps)
            .map_err(|entity_id| MergeError::SameNewId { entity_id })?;
        let [in_base, in_target, in_incoming] = one_part.changes;
        let base = base.after_changes(&in_base).into_owned();
        let incoming = incoming.after_changes(&in_incoming).into_owned();
        if !in_target.is_empty() {
            let renamed = target.with_changes(&in_target);
            let before = std::mem::replace(&mut target, renamed);
            loaded_target.get_or_insert(before);
        }
        listed_ids.extend(one_part.main_ids);
        let same_parts = one_part.same;
        // A Storey has the same View on both sides, also where a state is from before the Views.
        let before = target.clone();
        let incoming_is_main = info.source == MAIN
            || info
                .source
                .rsplit_once('/')
                .is_some_and(|(_, branch)| branch == MAIN);
        let shared = views::share_views([base, target, incoming], incoming_is_main);
        let [base, mut target, incoming] = shared.states;
        if shared.target_changed {
            loaded_target.get_or_insert(before);
        }
        let mut moved = provenance::moved_on(one_part.moved, shared.moved);
        if into_main {
            let (own, changes) = moved::move_own_new_ids([&base, &target, &incoming], &same_parts);
            if !own.is_empty() {
                moved = provenance::moved_on(moved, own);
                let moved_target = target.with_changes(&changes);
                let before = std::mem::replace(&mut target, moved_target);
                loaded_target.get_or_insert(before);
            }
        }
        let base_side = Side::of(&base);
        let target_side = Side::of(&target);
        let incoming_side = Side::of(&incoming);
        let parts = parts::Parts::of([&base, &target, &incoming]);
        if let Some(entity_id) = same_new_id(
            [
                &base_side.records,
                &target_side.records,
                &incoming_side.records,
            ],
            |_| true,
            |left, right| other_entities(left, right, &same_parts),
        )
        .or_else(|| {
            same_new_id(
                [&parts.base, &parts.target, &parts.incoming],
                parts::has_entity_id,
                |_, _| true,
            )
        }) {
            return Err(MergeError::SameNewId { entity_id });
        }
        let details = details::Details::of(
            [&base, &target, &incoming],
            [
                &base_side.records,
                &target_side.records,
                &incoming_side.records,
            ],
        );
        Ok(Self {
            base: base_side,
            target: target_side,
            incoming: incoming_side,
            target_snapshot: target,
            info,
            answers: BTreeMap::new(),
            fixes: Vec::new(),
            notes: Vec::new(),
            parts,
            moved,
            new_ids: listed_ids,
            details,
            loaded_target,
        })
    }

    /// The own new Main IDs of the target that moved up when the merge started, in the order
    /// of their old IDs; empty unless [`MergeSession::start_into_main`] moved some, or a Storey
    /// had another View on each side and the target took the other one (#579).
    pub fn moved(&self) -> &[IdMove] {
        &self.moved
    }

    /// The merge with the files of the three states that are no Project Records (e.g. a
    /// `notizen.txt`, see [`crate::load_other_files`]), in the order common state, target,
    /// incoming branch: each is merged as a whole by its path.
    pub fn with_other_files(mut self, files: [OtherFiles; 3]) -> Self {
        self.parts.add_files(files);
        self
    }

    /// What the entry `entity_id` is when it is no 3D Object: a CAD Attribute, a Storey, the
    /// Project Settings or a file; `None` for a 3D Object.
    pub fn part(&self, entity_id: &str) -> Option<MergePart> {
        self.parts.part(entity_id)
    }

    pub fn info(&self) -> &MergeInfo {
        &self.info
    }

    /// The entries of both steps and the result, from the three states and the answers.
    pub fn state(&self) -> MergeState {
        self.derive().state
    }

    /// Answers the entry `key`: [`MergeAnswer::Keep`] or [`MergeAnswer::Revert`] in step 1,
    /// [`MergeAnswer::Take`] or [`MergeAnswer::Skip`] in step 2, which waits for step 1. A
    /// contradiction of step 2 is answered per parameter instead, under `<key>|<path>` (e.g.
    /// `chg:wall-001|parameters.height`) with [`MergeAnswer::Target`] or
    /// [`MergeAnswer::Incoming`]. An answer can change until the finish. A changed step 1
    /// measures step 2 anew; answers of step 2 whose entry or contradiction is gone then drop.
    pub fn answer(&mut self, key: &str, answer: MergeAnswer) -> Result<(), MergeError> {
        let state = self.state();
        let (items, prefix) = if answer.is_step1() {
            (state.step1(), STEP1)
        } else {
            if !state.step1_done() {
                return Err(MergeError::StepOneFirst);
            }
            (state.step2(), STEP2)
        };
        let (entry, path) = match key.split_once(PARAMETER) {
            Some((entry, path)) => (entry, Some(path)),
            None => (key, None),
        };
        let unknown = || MergeError::UnknownEntry {
            key: key.to_string(),
        };
        let item = items
            .iter()
            .find(|item| item.key == entry)
            .ok_or_else(unknown)?;
        match &item.status {
            MergeItemStatus::Locked { blocker } | MergeItemStatus::Dropped { host: blocker } => {
                return Err(MergeError::Locked {
                    entity_id: item.entity_id.clone(),
                    blocker: blocker.clone(),
                });
            }
            MergeItemStatus::Open | MergeItemStatus::Decided(_) => {}
        }
        match (path, answer.is_per_parameter()) {
            (None, false) if !item.conflicts.is_empty() => {
                return Err(MergeError::AnswerPerParameter {
                    entity_id: item.entity_id.clone(),
                });
            }
            (None, false) => {}
            (Some(path), true) if item.conflicts.iter().any(|c| c.path == path) => {}
            _ => return Err(unknown()),
        }
        self.answers.insert(format!("{prefix}{key}"), answer);
        if answer.is_step1() {
            self.drop_stale_step2_answers();
        }
        self.drop_stale_fixes();
        Ok(())
    }

    /// „Alle behalten“: every entry of step 1 without an answer is kept.
    pub fn keep_all(&mut self) {
        for item in self.state().step1 {
            if !item.is_decided() {
                self.answers
                    .insert(format!("{STEP1}{}", item.key), MergeAnswer::Keep);
            }
        }
        self.drop_stale_step2_answers();
        self.drop_stale_fixes();
    }

    /// „Alle ohne Widerspruch übernehmen“: once step 1 is done, every entry of step 2
    /// without an answer and without a contradiction is taken. Contradictions and deletions
    /// against a change stay open.
    pub fn take_all_without_conflict(&mut self) {
        let state = self.state();
        if !state.step1_done() {
            return;
        }
        for item in &state.step2 {
            if !item.is_decided() && item.conflicts.is_empty() && item.against.is_empty() {
                self.answers
                    .insert(format!("{STEP2}{}", item.key), MergeAnswer::Take);
            }
        }
        self.drop_stale_fixes();
    }

    /// Repairs the component `entity_id`, which has a Validation Error in the result, with
    /// `fix`, in place of an earlier repair of it. The repairs apply again whenever the result
    /// is built anew; once the component has no error there or is gone, a repair drops with a
    /// note ([`MergeState::notes`]). Refused before the result and for a component without an
    /// error.
    pub fn fix(&mut self, entity_id: &str, fix: MergeFix) -> Result<(), MergeError> {
        let unfixed = self.derive().unfixed.ok_or(MergeError::NotDone)?;
        if !unfixed.has_error(entity_id) {
            return Err(MergeError::NoErrorToFix {
                entity_id: entity_id.to_string(),
            });
        }
        unfixed
            .check_fix(
                &self.target_snapshot,
                [&self.base, &self.target, &self.incoming],
                entity_id,
                fix,
            )
            .map_err(|error| MergeError::Fix {
                entity_id: entity_id.to_string(),
                message: error.to_string(),
            })?;
        self.fixes.retain(|(id, _)| id != entity_id);
        self.fixes.push((entity_id.to_string(), fix));
        self.notes.clear();
        Ok(())
    }

    /// Finishes the merge at `time` (RFC 3339, e.g. `2026-11-19T10:12:00Z`) with `short_id`,
    /// which makes the name of its Provenance file unique: the records to write and delete
    /// and the text of the merge commit. Refused while a step is open or the result has a
    /// Validation Error.
    /// IDs stay as they are: a merge into a branch other than `main`, where an object keeps the
    /// Branch ID of its origin (ADR 0019).
    pub fn finish(&self, time: &str, short_id: &str) -> Result<MergeOutcome, MergeError> {
        let state = self.finished_state()?;
        Ok(self.against_loaded_target(outcome::finish(
            &self.target_snapshot,
            &self.info,
            &state,
            None,
            &self.new_ids,
            &self.moved,
            ProvenanceStamp { time, short_id },
        )))
    }

    /// Finishes the merge into `main` like [`MergeSession::finish`], where every entity of the
    /// result with a Branch ID arrives for the first time and gets its Main ID (ADR 0019): the
    /// hosts and the entities without host first, then the subblocks level by level, so each
    /// after its host, each group by its time of creation in `creation_times` (by Branch ID, in seconds; one without a time after
    /// those with one), at equal times by Branch ID. Each gets the next number of its prefix,
    /// one more than the highest counter of the three states and every Main ID of the result.
    /// Its folder or entry, its `id` and every reference to it follow, with the Branch ID as
    /// `branchId` ([`crate::rename_ids`]); the Provenance file lists them under `mainIds`, the
    /// merge commit one line „- <Branch ID> heißt jetzt <Main ID>“ each.
    pub fn finish_into_main(
        &self,
        time: &str,
        short_id: &str,
        creation_times: &BTreeMap<String, i64>,
    ) -> Result<MergeOutcome, MergeError> {
        let state = self.finished_state()?;
        Ok(self.against_loaded_target(outcome::finish(
            &self.target_snapshot,
            &self.info,
            &state,
            Some(creation_times),
            &self.new_ids,
            &self.moved,
            ProvenanceStamp { time, short_id },
        )))
    }

    /// `outcome` with its records against the target as it lies in the project folder, once the
    /// start gave it other IDs (recognised by `branchId`, an old Freeform, moved up): the renamed
    /// records are deleted at their old paths and written at their new ones.
    fn against_loaded_target(&self, mut outcome: MergeOutcome) -> MergeOutcome {
        let Some(loaded) = &self.loaded_target else {
            return outcome;
        };
        let merged = self.target_snapshot.with_changes(&outcome.records);
        let paths: BTreeSet<PathBuf> = loaded
            .records()
            .iter()
            .chain(merged.records())
            .map(|record| record.relative_path().to_path_buf())
            .collect();
        outcome.records = paths
            .into_iter()
            .filter_map(|path| {
                let after = merged.record(&path).map(|record| record.text().to_string());
                let before = loaded.record(&path).map(|record| record.text());
                (before != after.as_deref()).then(|| ChangedRecord::new(loaded, path, after))
            })
            .collect();
        outcome
    }

    /// The entities of the result with a Branch ID, which [`MergeSession::finish_into_main`]
    /// gives Main IDs, each with the path of its record (relative to the project folder): for
    /// the orchestrator to find when each was created. Refused like the finish while a step is
    /// open or the result has a Validation Error.
    pub fn records_with_branch_ids(&self) -> Result<Vec<(String, PathBuf)>, MergeError> {
        let state = self.finished_state()?;
        let result = state.result().expect("the merge is done");
        Ok(outcome::branch_id_records(&self.target_snapshot, result))
    }

    /// The state of a merge that can finish: both steps done, no Validation Error in the
    /// result.
    fn finished_state(&self) -> Result<MergeState, MergeError> {
        let state = self.state();
        let result = state.result().ok_or(MergeError::NotDone)?;
        let error_count = result
            .report
            .diagnostics_of(crate::ValidationSeverity::Error)
            .count();
        if error_count > 0 {
            return Err(MergeError::ResultHasErrors { error_count });
        }
        Ok(state)
    }

    /// Drops, with a note, the repairs of components that have no error in the result built
    /// anew or are gone from it; without a result they wait.
    fn drop_stale_fixes(&mut self) {
        self.notes.clear();
        let Some(unfixed) = self.derive().unfixed else {
            return;
        };
        let mut notes = Vec::new();
        self.fixes.retain(|(id, fix)| {
            let why = if !unfixed.contains(id) {
                "fehlt im Ergebnis"
            } else if !unfixed.has_error(id) {
                "hat im Ergebnis keinen Fehler mehr"
            } else {
                return true;
            };
            notes.push(format!("„{}“ an {id} entfällt: {id} {why}.", fix.label()));
            false
        });
        self.notes = notes;
    }

    /// Drops the answers of step 2 whose entry or contradiction the changed step 1 took away.
    fn drop_stale_step2_answers(&mut self) {
        let step2 = self.state().step2;
        self.answers.retain(|key, _| match key.strip_prefix(STEP2) {
            Some(key) => match key.split_once(PARAMETER) {
                Some((key, path)) => step2.iter().any(|item| {
                    item.key == key && item.conflicts.iter().any(|conflict| conflict.path == path)
                }),
                None => step2.iter().any(|item| item.key == key),
            },
            None => true,
        });
    }
}

/// Prefix of the answers of step 1 and step 2 in [`MergeSession::answers`].
const STEP1: &str = "t:";
const STEP2: &str = "i:";
/// Between the key of an entry and the path of a contradicting parameter in the key of an
/// answer per parameter, e.g. `chg:wall-001|parameters.height`.
const PARAMETER: char = '|';

/// Writes the records of `outcome` below the project folder `root`, all or none.
pub fn write_merge_outcome(root: &Path, outcome: &MergeOutcome) -> Result<(), ProjectKernelError> {
    write_changed_records(root, &outcome.records)?;
    if let Err(error) = parts::write_files(root, &outcome.files, false) {
        let reverted: Vec<ChangedRecord> = outcome
            .records
            .iter()
            .map(ChangedRecord::reversed)
            .collect();
        let _ = write_changed_records(root, &reverted);
        return Err(error);
    }
    Ok(())
}

/// Gives the records [`write_merge_outcome`] wrote their text from before back, e.g. when the
/// merge commit failed after writing.
pub fn revert_merge_outcome(root: &Path, outcome: &MergeOutcome) -> Result<(), ProjectKernelError> {
    let reverted: Vec<ChangedRecord> = outcome
        .records
        .iter()
        .map(ChangedRecord::reversed)
        .collect();
    parts::write_files(root, &outcome.files, true)?;
    write_changed_records(root, &reverted)
}

/// The 3D Objects of one project state by ID, with the counters of its `id-counters.json`.
#[derive(Debug, Clone, Default)]
struct Side {
    records: Records,
    counters: BTreeMap<String, u64>,
}

type Records = BTreeMap<String, Record>;

/// A 3D Object of a side.
#[derive(Debug, Clone)]
struct Record {
    path: PathBuf,
    json: Value,
    /// The text of the record as its side has it, while the merge does not change it, so it
    /// is written word for word.
    text: Option<String>,
}

impl Record {
    fn host(&self) -> Option<&str> {
        object_host_reference(&self.json)
    }
}

impl Side {
    fn of(snapshot: &ProjectSnapshot) -> Self {
        let mut records = Records::new();
        for object in snapshot.objects() {
            if records.contains_key(object.id()) {
                continue;
            }
            let Some(record) = snapshot.record(object.record_path()) else {
                continue;
            };
            let Some(json) = record.json() else {
                continue;
            };
            records.insert(
                object.id().to_string(),
                Record {
                    path: record.relative_path().to_path_buf(),
                    json: json.clone(),
                    text: Some(record.text().to_string()),
                },
            );
        }
        let counters = snapshot
            .record(ID_COUNTERS_RECORD)
            .and_then(|record| record.json())
            .and_then(|json| json.get("counters"))
            .and_then(Value::as_object)
            .map(|counters| {
                counters
                    .iter()
                    .filter_map(|(prefix, counter)| Some((prefix.clone(), counter.as_u64()?)))
                    .collect()
            })
            .unwrap_or_default();
        Self { records, counters }
    }
}

/// The state with what deriving it found on the way.
struct Derived {
    state: MergeState,
    /// The result before its repairs, once both steps are done.
    unfixed: Option<outcome::Unfixed>,
}

impl MergeSession {
    fn derive(&self) -> Derived {
        let apart = self.details.step1(&self.base.records, &self.target.records);
        let mut raw1 = items::side_items(&apart.base, &apart.target);
        apart.describe(&mut raw1);
        raw1.extend(parts::side_items(&self.parts.base, &self.parts.target));
        let step1 = items::with_status(raw1, &self.answers, STEP1, items::removes_in_step1);
        let target = self.target_after(&step1);
        let parts_target = items::after_step1(&self.parts.base, &self.parts.target, &step1);
        let apart = self
            .details
            .step2(&self.base.records, &target, &self.incoming.records);
        let mut raw2 = items::incoming_items(&apart.base, &apart.target, &apart.incoming);
        apart.describe(&mut raw2);
        raw2.extend(self.parts.incoming_items(&parts_target));
        let step2 = items::with_status(raw2, &self.answers, STEP2, items::removes_in_step2);
        let mut state = MergeState {
            step1,
            step2,
            result: None,
            notes: self.notes.clone(),
        };
        let mut unfixed = None;
        if state.step2_done() {
            let sides = [&self.base, &self.target, &self.incoming];
            let (part_items, object_items): (Vec<MergeItem>, Vec<MergeItem>) = state
                .step2
                .iter()
                .cloned()
                .partition(|item| self.parts.has(&item.entity_id));
            let records =
                items::result_records(&apart.base, &apart.target, &apart.incoming, &object_items);
            let records = items::with_hosts(
                apart.joined(records, &object_items),
                [&target, &self.incoming.records],
            );
            let part_records = items::result_records(
                &self.parts.base,
                &parts_target,
                &self.parts.incoming,
                &part_items,
            );
            let parts_with = |records: &Records| {
                self.parts
                    .result(&self.target_snapshot, &part_records, &state, |id| {
                        !records.contains_key(id)
                            && sides.iter().any(|side| side.records.contains_key(id))
                    })
            };
            let mut parts = parts_with(&records);
            let check =
                outcome::Unfixed::of(&self.target_snapshot, sides, records, parts.records.clone());
            let (records, fixes) = check.fixed(&self.target_snapshot, sides, &self.fixes);
            // A component a repair left out takes its View Overrides along.
            if !fixes.is_empty() {
                parts = parts_with(&records);
            }
            state.result = Some(outcome::result(
                &self.target_snapshot,
                sides,
                &self.details,
                &records,
                &state,
                fixes,
                parts,
            ));
            unfixed = Some(check);
        }
        Derived { state, unfixed }
    }

    /// The 3D Objects of the target after the answers to the entries `step1`.
    fn target_after(&self, step1: &[MergeItem]) -> Records {
        let (base, target) = (&self.base.records, &self.target.records);
        let apart = self.details.step1(base, target);
        let records = items::after_step1(&apart.base, &apart.target, step1);
        items::with_hosts(apart.joined(records), [target, base])
    }
}

/// The first ID by which both the target and the incoming branch (of `[base, target,
/// incoming]`) have a record the common state lacks, with different contents, among the
/// records that are entities (`is_entity`) and, by `distinct`, not the same entity.
fn same_new_id(
    [base, target, incoming]: [&Records; 3],
    is_entity: impl Fn(&Record) -> bool,
    distinct: impl Fn(&Record, &Record) -> bool,
) -> Option<String> {
    incoming
        .iter()
        .find(|(id, record)| {
            !base.contains_key(*id)
                && is_entity(record)
                && target.get(*id).is_some_and(|other| {
                    !three_way::same(Some(&other.json), Some(&record.json))
                        && distinct(other, record)
                })
        })
        .map(|(id, _)| id.clone())
}

/// Whether two 3D Objects with the same ID are different entities: unless they are the same
/// detail of the same opening, promoted on both sides (`same_parts`, #645), or both have the same
/// `branchId`, as a component taken over into `main` (#460) and its branch have it after
/// recognising. A take-over makes no merge commit, so a later merge has it new on both sides,
/// with different records once one side changed it (#453): it is one component, whose
/// differences are contradictions, no reason to stop.
fn other_entities(left: &Record, right: &Record, same_parts: &BTreeSet<String>) -> bool {
    if (left.json.get("id").and_then(Value::as_str)).is_some_and(|id| same_parts.contains(id)) {
        return false;
    }
    let left = left.json.get("branchId").and_then(Value::as_str);
    left.is_none() || left != right.json.get("branchId").and_then(Value::as_str)
}

/// The component kind of a record, [`ComponentKind::Other`] for an unknown type.
fn kind_of(record: &Record) -> ComponentKind {
    ComponentKind::of_record(&record.json)
}
