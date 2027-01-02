//! The AI Change Set of an order (#222): the ordered entries the AI proposed with
//! „Änderung vorschlagen“ (a command) and „Patch vorschlagen“ (an AI Patch, #513), each with
//! its change for the Project Kernel, its Change Entries, its check result and the earlier
//! entries it depends on. Each entry is checked with the
//! Herkunft KI on the state after the earlier valid entries (Prüfen ohne Anwenden); an
//! invalid one goes back to the AI with the kernel's message, which may replace it exactly
//! once (AI Repair Attempt). An entry blocked by a lock for the AI may be replaced once too,
//! but only by the same change without the locked components (`without_locked.rs`, #512);
//! otherwise it stays with its question to the user (#226).
//! Full Access applies the valid entries at the end of the order (`full_access.rs`); Approval
//! (#223) keeps the set and lets the user decide per entry.
//! In a branch an entry keeps the random parts of the Branch IDs it created when first
//! checked: every later check and applying it give them again, so the IDs the AI and the
//! user saw are the ones the project gets, and a later entry may name them (#462).

use std::collections::BTreeSet;
use std::path::PathBuf;

use ai_provider::{AiToolCall, AiToolResult};
use project_kernel::{
    ChangeOutcome, ChangeSource, EntityKind, HostChain, IdRandom, LockedForAi, ProjectChange,
    ProjectSnapshot, ValidationReport, ValidationSeverity, check_change_with_report,
    promoted_details, saved_view_of,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::patch::ProposedPatch;
use super::patch_fields::{AiPatch, file_title};
use super::proposal::ProposedChange;
use super::without_locked::WithoutLocked;
use crate::profile::{Profiler, Stage};
use crate::{ChangeOperation, Orchestrator, ParameterChange, WorkingChange};

/// An entry of an AI Change Set as the chat shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AiSetEntry {
    /// What the AI proposed, by the name of the command, e.g. „Wand anlegen“; for an AI Patch
    /// (#513) the entry it changes, e.g. „Layer „Wand“ ändern“.
    pub title: String,
    pub status: AiEntryStatus,
    /// The Change Entries of an accepted entry, named after their components, in the
    /// kernel's order; none for a blocked one.
    pub changes: Vec<AiEntryChange>,
    /// The Validation Warnings the entry adds to the project, in the kernel's wording; the
    /// AI does not repair them.
    pub warnings: Vec<String>,
    /// Why a blocked entry is blocked: the kernel's message; why a lapsed one lapsed.
    #[serde(default)]
    #[specta(optional)]
    pub message: Option<String>,
    /// What an AI Patch changes (#514); left out for a command and for a patch that does not
    /// apply.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional)]
    pub patch: Option<AiPatch>,
}

/// What became of an entry of an AI Change Set.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum AiEntryStatus {
    /// Applied to the project.
    Accepted,
    /// Not applied: invalid also after the AI Repair Attempt, or blocked by the kernel.
    Blocked,
    /// Approval (#223): valid and not yet decided; shown in the preview.
    Open,
    /// Approval (#223): rejected by the user, or with an entry it depends on.
    Rejected,
    /// Ended undecided (E3), e.g. by a new order; only in what the orchestrator keeps of an
    /// AI Change Set that ended (#565).
    Lapsed,
}

/// A Change Entry of an entry, named after its component.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AiEntryChange {
    /// ID of the Project Entity, e.g. `wall-004`.
    pub entity_id: String,
    /// Its name for the chat: type and name or ID, e.g. „Wand wall-004“ or „Wand „Nord“
    /// (wall-004)“.
    pub label: String,
    pub operation: ChangeOperation,
    /// ID of the component a View Override draws (#596), which a click on the entry selects; left
    /// out for every other entity.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional)]
    pub component: Option<String>,
    /// The changed fields of an updated 3D Object, each with its name and its value before and
    /// after, as the Working Changes give them (#612); none for a created or deleted one and
    /// for any other Project Entity. They are for the user: the AI reads [`change_text`],
    /// which leaves them out.
    // specta takes the last of the two for whether TypeScript may leave it out.
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub parameters: Vec<ParameterChange>,
}

/// The project a set is checked on.
struct Base {
    snapshot: ProjectSnapshot,
    /// The validation of the open project it is, maybe with another ID-Schema.
    known: ValidationReport,
}

/// An AI Change Set: its entries in the order the AI proposed them.
#[derive(Default)]
pub(crate) struct ChangeSet {
    /// The project when the first entry came, on which the set is checked.
    base: Option<Base>,
    entries: Vec<SetEntry>,
    /// The state after the valid entries, on which the next entry is checked.
    state: Option<CheckedState>,
    /// The components locked for the AI that the user allowed once for this order (#226),
    /// by ID; every check of the set and applying it lift their locks.
    allowed_once: Vec<String>,
    /// In a branch: the source of the random parts of the checks, which gives each entry the
    /// parts it drew before again (see [`SetEntry::random_parts`]).
    random: Option<IdRandom>,
}

/// What the AI proposed as an entry.
#[derive(Clone)]
pub(crate) enum EntryProposal {
    /// A command, with „Änderung vorschlagen“.
    Command {
        change: Box<ProposedChange>,
        /// The input `change` was read from, by which its locked components are left out.
        input: Value,
    },
    /// An AI Patch, with „Patch vorschlagen“ (#513).
    Patch(ProposedPatch),
}

impl EntryProposal {
    /// What the AI proposed, as it named it in the call of the tool.
    pub(crate) fn input(&self) -> Value {
        match self {
            Self::Command { input, .. } => input.clone(),
            Self::Patch(patch) => {
                let patch = patch.provenance();
                json!({ "path": patch.path, "operations": patch.operations })
            }
        }
    }
}

/// The input of a tool that proposes an entry.
pub(crate) struct Proposal {
    pub(crate) proposal: EntryProposal,
    /// For an AI Repair Attempt: the number of the entry it replaces.
    pub(crate) replaces: Option<u32>,
}

/// An entry of an [`ChangeSet`].
#[derive(Clone)]
pub(crate) struct SetEntry {
    pub(crate) proposal: EntryProposal,
    /// The change of the kernel for the proposal on the state it was checked on.
    pub(crate) change: ProjectChange,
    /// What an AI Patch changes on that state; `None` for a command or a patch that does not
    /// apply.
    patch: Option<AiPatch>,
    pub(crate) check: EntryCheck,
    /// Whether the AI had its AI Repair Attempt for it.
    pub(crate) repaired: bool,
    /// For a replacement without the components locked for the AI (#512): the hint for the
    /// user that names them.
    omitted: Option<String>,
    /// The earlier entries it depends on, by index: entries that create a component it
    /// changes or puts something into (host before Subblock), or another Project Entity it
    /// needs (a View before its Saved View), or change the host of one whose
    /// host it changes again, promote or take back the detail it takes back or promotes again,
    /// or take something out of the `part` it takes back.
    pub(crate) depends_on: Vec<usize>,
    /// The random parts of the Branch IDs it created when checked, in their order; every
    /// later check and applying it take them again.
    pub(crate) random_parts: Vec<String>,
}

/// The check result of an entry.
#[derive(Clone)]
pub(crate) enum EntryCheck {
    /// Valid on the state after the earlier valid entries.
    Valid {
        /// The kernel's Change Entries.
        entries: Vec<project_kernel::ChangeEntry>,
        /// The same, named after their components.
        changes: Vec<AiEntryChange>,
        /// The Validation Warnings it adds.
        warnings: Vec<String>,
        /// The IDs of what its Project Entities need after it ([`needs_of`]), e.g. the hosts of a
        /// component up to the topmost Block.
        needs: BTreeSet<String>,
        /// What changes its host; in a box, which keeps the check result small.
        moves: Box<Moves>,
    },
    /// Invalid or blocked, with the kernel's message: the AI may repair it once.
    Invalid { message: String },
    /// Blocked because it would change components locked for the AI (AI Access or a locked
    /// Layer, #225), with the kernel's message: the only AI Repair Attempt is the same change
    /// without them (#512); as long as the entry stays, the user is asked (#226).
    Locked {
        locked: Vec<LockedForAi>,
        message: String,
    },
}

/// What an entry moves between hosts.
#[derive(Clone, Default)]
pub(crate) struct Moves {
    /// Its components that sit in another host after it than before, or in one only before or
    /// after, and the details it promotes or takes back.
    moved: BTreeSet<Moved>,
    /// The IDs of the components something sat directly in before it and no longer does.
    left: BTreeSet<String>,
}

/// Something that is at another place after an entry than before.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Moved {
    /// The component with this ID.
    Component(String),
    /// The detail of this name of the window or door with this ID: in a `part` or not.
    Detail {
        opening: String,
        detail: &'static str,
    },
}

/// A project state in the set with its validation.
struct CheckedState {
    snapshot: ProjectSnapshot,
    report: ValidationReport,
}

impl CheckedState {
    /// The state `snapshot`, validated from the validation `known` of another state of the
    /// project (#632).
    fn of(snapshot: ProjectSnapshot, known: &ValidationReport, profiler: &Profiler) -> Self {
        Self {
            report: profiler.time(Stage::Validate, || known.after(&snapshot)),
            snapshot,
        }
    }
}

/// The state after the valid entries of a set, for the reading tools of the order (#564).
pub(crate) struct ProposedState<'a> {
    pub(crate) snapshot: &'a ProjectSnapshot,
    pub(crate) report: &'a ValidationReport,
    /// How many valid entries it holds, at least one.
    pub(crate) entries: usize,
}

impl ChangeSet {
    pub(crate) fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub(crate) fn entries(&self) -> &[SetEntry] {
        &self.entries
    }

    /// How many AI Repair Attempts the AI used: entries it replaced or, blocked by a lock,
    /// tried to.
    pub(crate) fn repair_attempts(&self) -> u32 {
        self.entries.iter().filter(|entry| entry.repaired).count() as u32
    }

    /// Checks the entries `which` again in their order on `base`, the open project with the
    /// validation `known`, each on the state after the valid ones before it (Approval, #223: the
    /// open entries on the project as it is now); the other entries keep their check. Their
    /// dependencies stay as the AI proposed them; an entry valid only now (e.g. allowed once,
    /// #226) gets its dependencies then.
    pub(crate) fn recheck_on(
        &mut self,
        base: ProjectSnapshot,
        known: &ValidationReport,
        which: &[usize],
        profiler: &Profiler,
    ) {
        self.set_base(base, known);
        self.state = None;
        let allowed = self.allowed_once.clone();
        let was_valid: Vec<bool> = self.entries.iter().map(SetEntry::is_valid).collect();
        for &index in which {
            let proposal = self.entries[index].proposal.clone();
            let checked = self.check_entry(&proposal, index, &allowed, profiler);
            let entry = &mut self.entries[index];
            entry.change = checked.change;
            // One that applies no longer still shows what it was to change.
            entry.patch = checked.patch.or(entry.patch.take());
            entry.check = checked.check;
            entry.random_parts = checked.random_parts;
            if let Some(after) = checked.after {
                self.state = Some(after);
            }
        }
        let now_valid: Vec<usize> = which
            .iter()
            .copied()
            .filter(|&index| !was_valid[index] && self.entries[index].is_valid())
            .collect();
        self.find_dependencies_of(&now_valid);
    }

    /// The project after the valid entries of the last check, the base without one.
    pub(crate) fn checked_snapshot(&mut self, profiler: &Profiler) -> Option<&ProjectSnapshot> {
        self.base.as_ref()?;
        Some(&self.state(profiler).snapshot)
    }

    /// The state the next entry is checked on; `None` without a valid entry, when the open
    /// project is what there is.
    pub(crate) fn proposed(&self) -> Option<ProposedState<'_>> {
        let entries = self.entries.iter().filter(|entry| entry.is_valid()).count();
        let state = self.state.as_ref().filter(|_| entries > 0)?;
        Some(ProposedState {
            snapshot: &state.snapshot,
            report: &state.report,
            entries,
        })
    }

    /// The call `call` of a tool that proposes an entry, whose arguments `read` reads, on the
    /// open project of `orchestrator`: a new entry, or with `replaces` the AI Repair Attempt of
    /// an invalid entry or one blocked by a lock, which is then checked again together with the
    /// entries after it. The result tells the AI the number of the entry and its check result;
    /// an invalid entry is an error result with the kernel's message.
    pub(crate) fn propose(
        &mut self,
        orchestrator: &Orchestrator,
        call: &AiToolCall,
        read: fn(&Value) -> Result<Proposal, String>,
    ) -> AiToolResult {
        let profiler = &orchestrator.profiler;
        let result = |content: String, is_error: bool| AiToolResult {
            call_id: call.id.clone(),
            content,
            is_error,
        };
        // Either form of an ID names the component the records have (#462, #453).
        let arguments = match orchestrator.current_project() {
            Ok(project) => super::ids::with_record_ids(&project.id_aliases, &call.arguments),
            Err(_) => call.arguments.clone(),
        };
        let Proposal { proposal, replaces } = match read(&arguments) {
            Ok(proposal) => proposal,
            Err(message) => return result(message, true),
        };
        if self.base.is_none() {
            let base = orchestrator.current_project().and_then(|project| {
                let snapshot = orchestrator.with_id_scheme(project.snapshot.clone())?;
                Ok((snapshot, &project.report))
            });
            match base {
                Ok((snapshot, report)) => self.set_base(snapshot, report),
                Err(error) => return result(error.to_string(), true),
            }
        }
        let (index, notice) = match replaces {
            None => {
                let allowed = self.allowed_once.clone();
                let checked = self.check_entry(&proposal, self.entries.len(), &allowed, profiler);
                let notice = checked.notice;
                self.entries.push(SetEntry {
                    proposal,
                    change: checked.change,
                    patch: checked.patch,
                    check: checked.check,
                    repaired: false,
                    omitted: None,
                    depends_on: Vec::new(),
                    random_parts: checked.random_parts,
                });
                if let Some(after) = checked.after {
                    self.state = Some(after);
                }
                (self.entries.len() - 1, notice)
            }
            Some(number) => {
                let index = (number as usize).wrapping_sub(1);
                let mut notices = match self.entries.get_mut(index) {
                    Some(entry)
                        if !entry.repaired && matches!(entry.check, EntryCheck::Invalid { .. }) =>
                    {
                        entry.proposal = proposal;
                        entry.repaired = true;
                        self.recheck(profiler)
                    }
                    Some(entry) if !entry.repaired && entry.is_locked() => {
                        match self.replace_locked(index, proposal, profiler) {
                            Ok(notices) => notices,
                            Err(message) => return result(message, true),
                        }
                    }
                    _ => {
                        return result(
                            format!(
                                "Eintrag {number} kann nicht ersetzt werden: Ersetzen lässt sich \
                                 nur ein ungültiger oder für die KI gesperrter Eintrag, und nur \
                                 einmal."
                            ),
                            true,
                        );
                    }
                };
                (index, notices.swap_remove(index))
            }
        };
        self.find_dependencies();
        let offered = self.offered_replacement(index, profiler);
        let entry = &self.entries[index];
        let number = index + 1;
        match &entry.check {
            EntryCheck::Valid {
                changes, warnings, ..
            } => {
                let mut content = format!("Eintrag {number} gültig: {}", entry.title_for_ai());
                if !changes.is_empty() {
                    let done: Vec<String> = changes.iter().map(change_text).collect();
                    content.push_str(&format!(" ({})", done.join(", ")));
                }
                content.push('.');
                if let Some(notice) = notice {
                    content.push_str(&format!("\nHinweis: {notice}"));
                }
                if let Some(omitted) = &entry.omitted {
                    content.push_str(&format!("\n{omitted}"));
                }
                for warning in warnings {
                    content.push_str(&format!("\nWarnung (nicht reparieren): {warning}"));
                }
                result(content, false)
            }
            EntryCheck::Locked { message, .. } => {
                let rule = match offered {
                    Some(omitted) => format!(
                        "Für die KI gesperrte Bauteile änderst du nicht. Du darfst genau einmal \
                         einen Ersatz vorschlagen: propose_change mit replaces = {number} und \
                         derselben Änderung für dieselben Bauteile ohne {}. Ohne diesen Ersatz \
                         entscheidet der Nutzer.",
                        omitted.join(", ")
                    ),
                    None => "Für die KI gesperrte Bauteile änderst du nicht, auch nicht mit einem \
                             Ersatz; der Nutzer entscheidet."
                        .to_string(),
                };
                result(
                    format!("Eintrag {number} ist blockiert: {message}. {rule}"),
                    true,
                )
            }
            EntryCheck::Invalid { message } if entry.repaired => result(
                format!(
                    "Eintrag {number} ist auch mit dem Ersatz ungültig und bleibt blockiert: \
                     {message}. Kein weiterer Versuch."
                ),
                true,
            ),
            EntryCheck::Invalid { message } => {
                let tools = match &entry.proposal {
                    EntryProposal::Command { .. } => "propose_change",
                    EntryProposal::Patch(_) => "propose_patch oder propose_change",
                };
                result(
                    format!(
                        "Eintrag {number} ist ungültig: {message}. Du darfst genau einmal einen \
                         Ersatz vorschlagen: {tools} mit replaces = {number}."
                    ),
                    true,
                )
            }
        }
    }

    /// The AI Repair Attempt of the entry `index` blocked by a lock for the AI: `proposal`. It
    /// must be the change of the entry without the locked
    /// components and valid; then every entry is checked again, with the notices of
    /// [`Self::recheck`]. Otherwise the entry stays as it is, with its question to the user,
    /// and the error says so to the AI; the attempt is used up unless the entry allows no
    /// replacement at all.
    fn replace_locked(
        &mut self,
        index: usize,
        proposal: EntryProposal,
        profiler: &Profiler,
    ) -> Result<Vec<Option<String>>, String> {
        let number = index + 1;
        let Some(allowed) = self.entries[index].without_locked() else {
            return Err(format!(
                "Eintrag {number} kann nicht ersetzt werden: Ohne die für die KI gesperrten \
                 Bauteile bleibt von der Änderung nichts übrig, oder sie nennt sie nicht selbst. \
                 Der Nutzer entscheidet."
            ));
        };
        self.entries[index].repaired = true;
        let refused = |reason: String| {
            format!(
                "Der Ersatz gilt nicht, Eintrag {number} bleibt blockiert: {reason}. Kein \
                 weiterer Versuch; der Nutzer entscheidet."
            )
        };
        let same = match &proposal {
            EntryProposal::Command { input, .. } => allowed.is(input),
            EntryProposal::Patch(_) => false,
        };
        if !same {
            return Err(refused(format!(
                "Erlaubt ist nur dieselbe Änderung für dieselben Bauteile ohne {}",
                allowed.omitted.join(", ")
            )));
        }
        let names: Vec<String> = allowed
            .omitted
            .iter()
            .map(|id| label(id, &[&self.state(profiler).snapshot]))
            .collect();
        let original = self.entries[index].clone();
        let entry = &mut self.entries[index];
        entry.proposal = proposal;
        entry.omitted = Some(format!(
            "Ausgelassen, weil für die KI gesperrt: {}",
            names.join(", ")
        ));
        let notices = self.recheck(profiler);
        let reason = match &self.entries[index].check {
            EntryCheck::Valid { .. } => return Ok(notices),
            EntryCheck::Invalid { message } | EntryCheck::Locked { message, .. } => message.clone(),
        };
        // Neither the original nor its replacement changes the state for the other entries.
        self.entries[index] = original;
        Err(refused(reason))
    }

    /// The locked components that a replacement of the entry `index`, the last one, may leave
    /// out: only while it is blocked by a lock without an AI Repair Attempt, and the change
    /// without them is valid.
    fn offered_replacement(&mut self, index: usize, profiler: &Profiler) -> Option<Vec<String>> {
        let entry = &self.entries[index];
        if entry.repaired {
            return None;
        }
        let allowed = entry.without_locked()?;
        let proposal = EntryProposal::Command {
            change: Box::new(allowed.proposal()?),
            input: Value::Null,
        };
        let once = self.allowed_once.clone();
        let checked = self.check_entry(&proposal, index, &once, profiler);
        matches!(checked.check, EntryCheck::Valid { .. }).then_some(allowed.omitted)
    }

    /// The change to apply for the entry `index` to the project `on_disk`. An AI Patch is
    /// applied anew to its file as it is there: its text from the last check would take back
    /// what others changed in the file since. The error is the check result if it does not
    /// apply any more.
    pub(crate) fn change_for(
        &mut self,
        index: usize,
        on_disk: &ProjectSnapshot,
    ) -> Result<ProjectChange, EntryCheck> {
        let entry = &mut self.entries[index];
        if let EntryProposal::Patch(patch) = &entry.proposal {
            let patched = patch
                .on(on_disk, &self.allowed_once)
                .map_err(|message| EntryCheck::Invalid { message })?;
            if let Some(locked) = patched.locked {
                return Err(locked);
            }
            entry.change = patched.change;
            entry.patch = Some(patched.patch);
        }
        Ok(entry.change.clone())
    }

    /// The entry `index` was refused when applied: it is no longer valid but `check`, blocked
    /// or invalid with the kernel's message.
    pub(crate) fn refused(&mut self, index: usize, check: EntryCheck) {
        self.entries[index].check = check;
    }

    /// The entry `index` was applied with the kernel's Change Entries `applied`: they become
    /// those of the entry, named after their components as the first of `snapshots` that
    /// has them shows them.
    pub(crate) fn applied(
        &mut self,
        index: usize,
        applied: Vec<project_kernel::ChangeEntry>,
        snapshots: &[&ProjectSnapshot],
    ) {
        if let EntryCheck::Valid {
            entries, changes, ..
        } = &mut self.entries[index].check
        {
            *changes = applied
                .iter()
                .map(|entry| entry_change(entry, snapshots))
                .collect();
            *entries = applied;
        }
    }

    /// Allows the components `ids` locked for the AI once (*Einmalig erlauben*, #226): from
    /// now on the set is checked and applied with their locks lifted, for this order only.
    pub(crate) fn allow_once(&mut self, ids: &[String]) {
        for id in ids {
            if !self.allowed_once.contains(id) {
                self.allowed_once.push(id.clone());
            }
        }
    }

    /// The Herkunft of the changes of the set: the AI, with the components allowed once.
    pub(crate) fn source(&self) -> ChangeSource {
        ChangeSource::Ai {
            allowed_once: self.allowed_once.clone(),
        }
    }

    /// The entries for the chat; an entry still valid counts as accepted.
    pub(crate) fn summary(&self) -> Vec<AiSetEntry> {
        self.entries
            .iter()
            .map(|entry| {
                entry.shown(if entry.is_valid() {
                    AiEntryStatus::Accepted
                } else {
                    AiEntryStatus::Blocked
                })
            })
            .collect()
    }

    /// Makes `base`, the open project with the validation `known`, the project the set is
    /// checked on; in a branch its new IDs come from a
    /// source that gives each entry its random parts again.
    fn set_base(&mut self, base: ProjectSnapshot, known: &ValidationReport) {
        let (snapshot, random) = match crate::id_scheme::replaying(base.id_scheme()) {
            Some((scheme, random)) => (base.with_id_scheme(scheme), Some(random)),
            None => (base, None),
        };
        self.base = Some(Base {
            snapshot,
            known: known.clone(),
        });
        self.random = random;
    }

    /// Checks `proposal` as the entry `index` (the next one for a new entry) on the state
    /// after the valid entries, with the random parts the entry drew before.
    fn check_entry(
        &mut self,
        proposal: &EntryProposal,
        index: usize,
        allowed: &[String],
        profiler: &Profiler,
    ) -> Checked {
        let parts = self
            .entries
            .get(index)
            .map(|entry| entry.random_parts.clone())
            .unwrap_or_default();
        let random = self.random.clone();
        if let Some(random) = &random {
            random.replay(&parts);
        }
        let state = self.state(profiler);
        let mut checked = check(&state.snapshot, &state.report, proposal, allowed, profiler);
        checked.random_parts = random.map(|random| random.given()).unwrap_or_default();
        checked
    }

    /// The state after the valid entries, the base before the first.
    fn state(&mut self, profiler: &Profiler) -> &CheckedState {
        if self.state.is_none() {
            let base = self
                .base
                .as_ref()
                .expect("the base comes with the first entry");
            let state = CheckedState::of(base.snapshot.clone(), &base.known, profiler);
            self.state = Some(state);
        }
        self.state.as_ref().expect("the state was just set")
    }

    /// Checks every entry again in order, from the base: after a replacement, the entries
    /// after it are checked on the state the replacement leaves. The notice of each entry
    /// ([`ProposedChange::notice`]), in their order.
    fn recheck(&mut self, profiler: &Profiler) -> Vec<Option<String>> {
        self.state = None;
        let allowed = self.allowed_once.clone();
        let mut notices = Vec::new();
        for index in 0..self.entries.len() {
            let proposal = self.entries[index].proposal.clone();
            let checked = self.check_entry(&proposal, index, &allowed, profiler);
            let entry = &mut self.entries[index];
            entry.change = checked.change;
            entry.patch = checked.patch;
            entry.check = checked.check;
            entry.random_parts = checked.random_parts;
            notices.push(checked.notice);
            if let Some(after) = checked.after {
                self.state = Some(after);
            }
        }
        notices
    }

    /// Sets [`SetEntry::depends_on`] of every entry: an earlier valid entry it depends on
    /// created one of the Project Entities among its Change Entries, or one they need, e.g. a
    /// host at any level, or changed the host of one whose host it changes again, or promoted or took back
    /// the same detail, or emptied the `part` it takes back, which needs that.
    fn find_dependencies(&mut self) {
        let all: Vec<usize> = (0..self.entries.len()).collect();
        self.find_dependencies_of(&all);
    }

    /// Sets [`SetEntry::depends_on`] of the entries `which` as [`Self::find_dependencies`]
    /// does for all.
    fn find_dependencies_of(&mut self, which: &[usize]) {
        let created: Vec<BTreeSet<String>> = self
            .entries
            .iter()
            .map(|entry| match &entry.check {
                EntryCheck::Valid { entries, .. } => entries
                    .iter()
                    .filter(|change| change.operation() == project_kernel::ChangeOperation::Created)
                    .map(|change| change.entity_id().to_string())
                    .collect(),
                EntryCheck::Invalid { .. } | EntryCheck::Locked { .. } => BTreeSet::new(),
            })
            .collect();
        let moves: Vec<Moves> = self
            .entries
            .iter()
            .map(|entry| match &entry.check {
                EntryCheck::Valid { moves, .. } => Moves::clone(moves),
                EntryCheck::Invalid { .. } | EntryCheck::Locked { .. } => Moves::default(),
            })
            .collect();
        for &index in which {
            let entry = &mut self.entries[index];
            let EntryCheck::Valid {
                entries,
                needs,
                moves: moves_again,
                ..
            } = &entry.check
            else {
                entry.depends_on.clear();
                continue;
            };
            let named: BTreeSet<&str> = entries
                .iter()
                .map(|change| change.entity_id())
                .chain(needs.iter().map(String::as_str))
                .collect();
            let taken_back = match &entry.change {
                ProjectChange::DemotePart(id) => Some(id),
                _ => None,
            };
            entry.depends_on = (0..index)
                .filter(|&earlier| {
                    created[earlier]
                        .iter()
                        .any(|id| named.contains(id.as_str()) && !own(entries, id))
                        || !moves[earlier].moved.is_disjoint(&moves_again.moved)
                        || taken_back.is_some_and(|part| moves[earlier].left.contains(part))
                })
                .collect();
        }
    }
}

impl SetEntry {
    /// Its name for the user: the title for a proposal of the kernel's description of its
    /// change, e.g. „Wand anlegen“, or „Transformieren“ for a transformation without copies;
    /// for an AI Patch the entry it changes, or its file if it does not apply.
    fn title(&self) -> String {
        match (&self.proposal, &self.patch) {
            (EntryProposal::Command { .. }, _) => {
                self.change.describe().proposal_title().to_string()
            }
            (EntryProposal::Patch(_), Some(patch)) => patch.title(),
            (EntryProposal::Patch(patch), None) => file_title(&patch.file()),
        }
    }

    /// Its name for the AI: the title, for an AI Patch its file and fields.
    fn title_for_ai(&self) -> String {
        self.patch
            .as_ref()
            .map_or_else(|| self.title(), AiPatch::text)
    }

    pub(crate) fn is_valid(&self) -> bool {
        matches!(self.check, EntryCheck::Valid { .. })
    }

    /// Whether it is blocked by a lock for the AI and waits for the user's answer (#226).
    pub(crate) fn is_locked(&self) -> bool {
        matches!(self.check, EntryCheck::Locked { .. })
    }

    /// Its change without the components locked for the AI, when it is blocked by their lock
    /// and something is left without them; never for an AI Patch, which names one file.
    fn without_locked(&self) -> Option<WithoutLocked> {
        let EntryCheck::Locked { locked, .. } = &self.check else {
            return None;
        };
        match &self.proposal {
            EntryProposal::Command { input, .. } => WithoutLocked::of(input, locked),
            EntryProposal::Patch(_) => None,
        }
    }

    /// The entry for the chat with `status`: its Change Entries and warnings when it is
    /// valid, before them the hint at the locked components it leaves out; the kernel's
    /// message when not.
    pub(crate) fn shown(&self, status: AiEntryStatus) -> AiSetEntry {
        match &self.check {
            EntryCheck::Valid {
                changes, warnings, ..
            } => AiSetEntry {
                title: self.title(),
                status,
                changes: changes.clone(),
                warnings: self.omitted.iter().chain(warnings).cloned().collect(),
                message: None,
                patch: self.patch.clone(),
            },
            EntryCheck::Invalid { message } | EntryCheck::Locked { message, .. } => AiSetEntry {
                title: self.title(),
                status,
                changes: Vec::new(),
                warnings: Vec::new(),
                message: Some(message.clone()),
                patch: self.patch.clone(),
            },
        }
    }
}

/// Whether `id` is created by the Change Entries `entries` themselves.
fn own(entries: &[project_kernel::ChangeEntry], id: &str) -> bool {
    entries.iter().any(|change| {
        change.entity_id() == id && change.operation() == project_kernel::ChangeOperation::Created
    })
}

/// The IDs of the hosts of the 3D Objects `ids` in `snapshot`, of each up to its topmost Block.
pub(super) fn host_references<'i>(
    snapshot: &ProjectSnapshot,
    ids: impl IntoIterator<Item = &'i str>,
) -> BTreeSet<String> {
    ids.into_iter()
        .filter_map(|id| snapshot.first_object(id))
        .flat_map(|object| HostChain::of(snapshot, object).hosts().to_vec())
        .map(|host| host.id().to_string())
        .collect()
}

/// The IDs of the Project Entities that those among `entries` need in `snapshot`: a 3D Object its
/// hosts up to the topmost Block, a View its Storey, a Saved View its View, a View Override its
/// View and the component it draws, also where the entry removed it.
fn needs_of(
    snapshot: &ProjectSnapshot,
    entries: &[project_kernel::ChangeEntry],
) -> BTreeSet<String> {
    let changed: BTreeSet<&str> = entries.iter().map(|entry| entry.entity_id()).collect();
    let mut needs = host_references(snapshot, changed.iter().copied());
    let storeys = snapshot
        .views()
        .iter()
        .filter(|view| changed.contains(view.id()))
        .filter_map(|view| view.storey_reference());
    let views = snapshot
        .saved_views()
        .iter()
        .filter(|saved_view| changed.contains(saved_view.id()))
        .filter_map(|saved_view| saved_view.view_reference());
    let views_of_overrides = snapshot
        .view_overrides()
        .iter()
        .filter(|view_override| changed.contains(view_override.id()))
        .map(|view_override| view_override.view_id());
    let drawn = entries.iter().filter_map(overridden_component);
    needs.extend(
        storeys
            .chain(views)
            .chain(views_of_overrides)
            .chain(drawn)
            .map(str::to_string),
    );
    needs
}

/// The 3D Objects among `entries` that `before` and `after` have with another host, and the
/// details only one of them has promoted.
fn moved_between_hosts(
    before: &ProjectSnapshot,
    after: &ProjectSnapshot,
    entries: &[project_kernel::ChangeEntry],
) -> BTreeSet<Moved> {
    entries
        .iter()
        .map(|entry| entry.entity_id())
        .filter(|id| {
            before
                .first_object(id)
                .zip(after.first_object(id))
                .is_some_and(|(old, new)| old.host_reference() != new.host_reference())
        })
        .map(|id| Moved::Component(id.to_string()))
        .chain(
            promoted(before)
                .symmetric_difference(&promoted(after))
                .cloned(),
        )
        .collect()
}

/// Every promoted detail of `snapshot`, as a [`Moved::Detail`].
fn promoted(snapshot: &ProjectSnapshot) -> BTreeSet<Moved> {
    promoted_details(snapshot)
        .into_iter()
        .flat_map(|(opening, details)| {
            details.into_iter().map(move |(detail, _)| Moved::Detail {
                opening: opening.to_string(),
                detail: detail.name(),
            })
        })
        .collect()
}

/// The IDs of the direct hosts in `before` of the 3D Objects among `entries` that `after` has in
/// another host, in none or not at all.
fn left_hosts(
    before: &ProjectSnapshot,
    after: &ProjectSnapshot,
    entries: &[project_kernel::ChangeEntry],
) -> BTreeSet<String> {
    let host_in = |snapshot: &ProjectSnapshot, id: &str| {
        let object = snapshot.first_object(id)?;
        object.host_reference().map(str::to_string)
    };
    entries
        .iter()
        .map(|entry| entry.entity_id())
        .filter_map(|id| {
            host_in(before, id).filter(|host| host_in(after, id).as_ref() != Some(host))
        })
        .collect()
}

/// What checking a proposal gave.
struct Checked {
    change: ProjectChange,
    /// What an AI Patch changes, see [`SetEntry::patch`].
    patch: Option<AiPatch>,
    check: EntryCheck,
    /// The notice of its parameters that fell back ([`ProposedChange::notice`]).
    notice: Option<String>,
    /// The state after it, when it is valid.
    after: Option<CheckedState>,
    /// The random parts of the Branch IDs it created, see [`SetEntry::random_parts`].
    random_parts: Vec<String>,
}

/// Checks `proposal` with the Herkunft KI, the components `allowed` allowed once, on the
/// state `snapshot` with its validation `report`.
fn check(
    snapshot: &ProjectSnapshot,
    report: &ValidationReport,
    proposal: &EntryProposal,
    allowed: &[String],
    profiler: &Profiler,
) -> Checked {
    let not_applied = |change, patch, check, notice| Checked {
        change,
        patch,
        check,
        notice,
        after: None,
        random_parts: Vec::new(),
    };
    let (change, patch, notice) = match proposal {
        EntryProposal::Command { change, .. } => {
            let kernel_change = change.kernel_change(snapshot);
            if let Some(message) = change.refusal(snapshot) {
                return not_applied(kernel_change, None, EntryCheck::Invalid { message }, None);
            }
            (kernel_change, None, change.notice(snapshot))
        }
        EntryProposal::Patch(patch) => match patch.on(snapshot, allowed) {
            Ok(patched) => match patched.locked {
                Some(locked) => {
                    return not_applied(patched.change, Some(patched.patch), locked, None);
                }
                None => (patched.change, Some(patched.patch), None),
            },
            Err(message) => {
                return not_applied(
                    ProjectChange::ReplaceRecords(Vec::new()),
                    None,
                    EntryCheck::Invalid { message },
                    None,
                );
            }
        },
    };
    let source = ChangeSource::Ai {
        allowed_once: allowed.to_vec(),
    };
    let checked = match check_change_with_report(snapshot, Some(report), &change, &source) {
        Ok(checked) => checked,
        Err(error) => {
            let message = error.to_string();
            return not_applied(change, patch, EntryCheck::Invalid { message }, notice);
        }
    };
    profiler.validated(checked.validations());
    let (outcome, after) = checked.into_parts();
    let Some(after) = after else {
        return not_applied(change, patch, blocked(&outcome), notice);
    };
    let warnings = new_warnings(report, outcome.report());
    let needs = needs_of(&after, outcome.entries());
    let changes = outcome
        .entries()
        .iter()
        .map(|entry| entry_change(entry, &[&after, snapshot]))
        .collect();
    Checked {
        change,
        patch,
        check: EntryCheck::Valid {
            entries: outcome.entries().to_vec(),
            changes,
            warnings,
            needs,
            moves: Box::new(Moves {
                moved: moved_between_hosts(snapshot, &after, outcome.entries()),
                left: left_hosts(snapshot, &after, outcome.entries()),
            }),
        },
        notice,
        after: Some(CheckedState {
            snapshot: after,
            report: outcome.report().clone(),
        }),
        random_parts: Vec::new(),
    }
}

/// The check result of the blocked change with `outcome`: locked for the AI, or invalid.
pub(crate) fn blocked(outcome: &ChangeOutcome) -> EntryCheck {
    let message = error_message(outcome.report());
    if outcome.locked_for_ai().is_empty() {
        EntryCheck::Invalid { message }
    } else {
        EntryCheck::Locked {
            locked: outcome.locked_for_ai().to_vec(),
            message,
        }
    }
}

/// The Validation Errors of `report`, in the kernel's wording.
pub(crate) fn error_message(report: &ValidationReport) -> String {
    report
        .diagnostics_of(ValidationSeverity::Error)
        .map(|diagnostic| diagnostic.message())
        .collect::<Vec<_>>()
        .join("; ")
}

/// The Validation Warnings of `after` that `before` lacks, by path and message.
fn new_warnings(before: &ValidationReport, after: &ValidationReport) -> Vec<String> {
    let key = |diagnostic: &project_kernel::ValidationDiagnostic| {
        (
            diagnostic.path().map(PathBuf::from),
            diagnostic.message().to_string(),
        )
    };
    let known: BTreeSet<_> = before
        .diagnostics_of(ValidationSeverity::Warning)
        .map(key)
        .collect();
    after
        .diagnostics_of(ValidationSeverity::Warning)
        .filter(|diagnostic| !known.contains(&key(diagnostic)))
        .map(|diagnostic| diagnostic.message().to_string())
        .collect()
}

/// The kernel's Change Entry `entry`, named after its component as the first of
/// `snapshots` that has it shows it.
pub(super) fn entry_change(
    entry: &project_kernel::ChangeEntry,
    snapshots: &[&ProjectSnapshot],
) -> AiEntryChange {
    let change = crate::ChangeEntry::from(entry);
    let parameters = match entry.entity_kind() {
        EntityKind::Object3d => WorkingChange::from(entry).parameters,
        _ => Vec::new(),
    };
    AiEntryChange {
        label: label(&change.entity_id, snapshots),
        entity_id: change.entity_id,
        operation: change.operation,
        component: overridden_component(entry).map(str::to_string),
        parameters,
    }
}

/// The component whose drawing the Change Entry `entry` of a View Override changes; `None` for
/// every other entity.
pub(super) fn overridden_component(entry: &project_kernel::ChangeEntry) -> Option<&str> {
    (entry.entity_kind() == EntityKind::ViewOverride)
        .then(|| entry.record_name())
        .flatten()
        .filter(|id| !id.is_empty())
}

/// The name of the Project Entity `id` for the chat: its type in German and its name, or
/// its ID, e.g. „Wand wall-004“, „Wand „Nord“ (wall-004)“, „Geschoss „EG“ (storey-ground)“,
/// „Saved View „Umbau 1:50“ (saved-view-001)“, „View Override override-001 von Wand wall-004“; a
/// name that is just the type is left out.
pub(super) fn label(id: &str, snapshots: &[&ProjectSnapshot]) -> String {
    let named = |kind: &str, name: Option<&str>| match name {
        // A new wall is named „Wand“, which says nothing beside the type.
        Some(name) if !name.is_empty() && name != kind => format!("{kind} „{name}“ ({id})"),
        _ => format!("{kind} {id}"),
    };
    for snapshot in snapshots {
        if let Some(object) = snapshot.first_object(id) {
            return named(object.kind().display_name(), object.name());
        }
        if let Some(storey) = snapshot.first_storey(id) {
            return named("Geschoss", Some(storey.name()));
        }
        if let Some(view) = snapshot.views().iter().find(|view| view.id() == id) {
            return named(EntityKind::View.label(), view.name());
        }
        if let Ok(saved_view) = saved_view_of(snapshot, id) {
            return named(EntityKind::SavedView.label(), Some(saved_view.name()));
        }
        let mut overrides = snapshot.view_overrides().iter();
        if let Some(view_override) = overrides.find(|view_override| view_override.id() == id) {
            let name = format!("{} {id}", EntityKind::ViewOverride.label());
            return match view_override.related_object_reference() {
                Some(component) => format!("{name} von {}", label(component, snapshots)),
                None => name,
            };
        }
    }
    id.to_string()
}

/// „Wand wall-004 erstellt“: a Change Entry for the AI.
pub(super) fn change_text(change: &AiEntryChange) -> String {
    let done = match change.operation {
        ChangeOperation::Created => "erstellt",
        ChangeOperation::Updated => "geändert",
        ChangeOperation::Deleted => "gelöscht",
    };
    format!("{} {done}", change.label)
}
