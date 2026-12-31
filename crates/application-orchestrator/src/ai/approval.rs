//! Approval (#223): the AI Change Set of an order stays open, one per project, until the user
//! has decided over each entry. Its valid open entries make a preview: the scenes of the
//! project as they would be after them, with only the components they create, change or
//! delete, each marked `proposed`; a deleted one comes from the scenes of the project as it
//! is, and so does, in a floor plan, one the entries hide there (#596). *Annehmen* applies
//! entries through „Änderung anwenden“ with the Herkunft KI, one Undo Step „KI: <Auftrag
//! gekürzt>“ per decision; *Ablehnen* takes them out of the set, with the entries that depend
//! on them. An entry is acceptable only once every entry it depends on is accepted.
//!
//! Every change of the open project checks the open entries again on the project as it is now
//! ([`Orchestrator::recheck_ai_set`]): an entry a change of the user makes invalid is
//! blocked, without a new request to the AI. Opening, creating or closing a project and a new
//! order discard the set. Once no entry is open (each accepted, rejected or blocked), the
//! set is finished ([`Orchestrator::ai_set_finished`]). A set discarded or ended by changes
//! of the user lapses (E3): its Provenance Log records the entries still open as rejected,
//! „verfallen: <Grund>“.
//!
//! An entry blocked by a lock for the AI waits for the user's answer (#226,
//! `lock_question.rs`) and keeps the set open; in Full Access the set stays open for these
//! questions alone.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use geometry::GeometryEngine;
use project_kernel::{ChangeOperation as KernelOperation, ProjectSnapshot, ProvenanceResultEntry};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::AiMode;
use super::change_set::{
    AiEntryChange, AiEntryStatus, AiSetEntry, ChangeSet, EntryCheck, SetEntry, host_references,
    overridden_component,
};
use super::chat::SetOutcome;
use super::lock_question::AiLockQuestion;
use super::patch_fields::AiPatch;
use super::provenance::{OrderRecord, lapsed_entries, log_failure, result_entries};
use crate::profile::Profiler;
use crate::progress::Progress;
use crate::saved_views::ViewSessions;
use crate::scene::{
    ComponentSources, MeshCache, MeshStore, ProjectScenes, RenovationDisplay, SceneGeometry,
};
use crate::state_scene::StatePainter;
use crate::{
    AllStoreysScene, ChangeEntry, ChangeResult, ChangeStatus, OpenProject, Orchestrator,
    OrchestratorError, StoreyScene, ViewScene,
};

/// The open AI Change Set of the project, as the chat and the views show it.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AiOpenSet {
    /// The text of the order that proposed it.
    pub order: String,
    /// The entries not yet decided, in the order the AI proposed them: open ones and those
    /// blocked now.
    pub entries: Vec<AiOpenEntry>,
    /// The preview of the open entries.
    pub preview: AiPreview,
}

/// An entry of the open AI Change Set not yet decided.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AiOpenEntry {
    /// Its number in the set, from 1, which [`Orchestrator::decide_ai_entries`] takes.
    pub number: u32,
    /// What the AI proposed, by the name of the command, e.g. „Wand anlegen“; for an AI Patch
    /// the entry it changes, e.g. „Layer „Wand“ ändern“.
    pub title: String,
    /// `open`, or `blocked` when it is not valid on the project as it is now.
    pub status: AiEntryStatus,
    /// Whether it can be accepted now: open, and every entry it depends on accepted.
    pub acceptable: bool,
    /// The numbers of the earlier entries it depends on (host before Subblock: an entry that
    /// creates a component it changes or puts something into).
    pub depends_on: Vec<u32>,
    /// Its Change Entries on the project now, named after their components; none when
    /// blocked.
    pub changes: Vec<AiEntryChange>,
    /// The Validation Warnings it adds, in the kernel's wording.
    pub warnings: Vec<String>,
    /// Why it is blocked: the kernel's message.
    #[specta(optional)]
    pub message: Option<String>,
    /// The question to the user when it is blocked by a lock for the AI (#226).
    #[specta(optional)]
    pub question: Option<AiLockQuestion>,
    /// What an AI Patch changes (#514): file, fields, old and new values, also when it is
    /// blocked; left out for a command and for a patch that never applied.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(optional)]
    pub patch: Option<AiPatch>,
}

/// What the entries of an open AI Change Set do to a component, as the preview marks it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum AiProposed {
    Created,
    Updated,
    Deleted,
    /// Only in a floor plan (#596): it stays in the project, but the plan no longer shows it, e.g.
    /// since a View Override hides it.
    Hidden,
}

/// The preview of an open AI Change Set: the scenes of the project after its open entries,
/// with only the components they create, change or delete, every wall and mesh of them
/// with `proposed`. A deleted component is shown as it is now, and so is, in a floor plan, one
/// the entries hide there (#596). The views draw it over the scenes of the project, highlighted;
/// it is not selectable. Each view shows of it what it shows of the project, e.g. nothing its
/// Umbau-Filter hides already (#593), and 3D no View Override.
#[derive(Debug, Clone, Default, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AiPreview {
    /// One scene per Storey of the project after the entries, in their order.
    pub scenes: Vec<StoreyScene>,
    /// One scene per open Saved View (#593), in the order they were opened, each without the
    /// Storey below; left out without one.
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    #[specta(optional)]
    pub view_scenes: Vec<ViewScene>,
    /// The meshes of all Storeys together, for the 3D view.
    pub all_storeys_scene: AllStoreysScene,
}

/// The decision of the user over entries of the open AI Change Set.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum AiDecision {
    Accept,
    Reject,
}

/// The open AI Change Set of the project with the decisions so far.
pub(crate) struct OpenSet {
    /// What the Provenance Log records of the order (#227).
    pub(super) record: OrderRecord,
    pub(super) set: ChangeSet,
    /// Per entry: `Accepted`, `Rejected`, or `None` while not decided.
    pub(super) decisions: Vec<Option<AiEntryStatus>>,
    /// The mode of its order: in Full Access (#226) the set stays open only for the questions
    /// about locks, and an entry the user allows is applied at once.
    pub(super) mode: AiMode,
    /// Per entry: whether the Provenance Log of the order has it already. In Full Access the
    /// log is written once the set is applied (#227); the entries answered later (#226) get
    /// a log of their own once no question is left.
    logged: Vec<bool>,
    /// Per entry: whether it was open at some time (valid, or waiting for an answer about a
    /// lock). Such an entry that ends undecided lapsed (E3); one blocked since the order is
    /// logged as blocked.
    was_open: Vec<bool>,
    preview: AiPreview,
    /// The geometry of the meshes of the preview, for the Mesh-Store once it goes out.
    preview_geometry: Arc<SceneGeometry>,
    /// The display meshes of the preview, apart from those of the project.
    meshes: MeshCache,
}

/// Why an open AI Change Set lapsed before the user decided over every entry (E3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Lapse {
    /// A new order discards it.
    NewOrder,
    /// The project was closed, or another one opened or created.
    ProjectClosed,
    /// The user switched to another Model Branch (#360).
    BranchSwitched,
    /// The user finished a merge into the current Model Branch (#363).
    MergeFinished,
}

impl Lapse {
    /// The reason in the Provenance Log, after „verfallen: “.
    fn reason(self) -> &'static str {
        match self {
            Self::NewOrder => "neuer Auftrag",
            Self::ProjectClosed => "Projekt geschlossen",
            Self::BranchSwitched => "Branch gewechselt",
            Self::MergeFinished => "Merge abgeschlossen",
        }
    }
}

/// An AI Change Set over all of whose entries the user decided, for the Provenance Log
/// (#227).
pub(crate) struct FinishedSet {
    pub(crate) record: OrderRecord,
    /// The result of every entry in the order the AI proposed them, with its decision.
    pub(crate) entries: Vec<ProvenanceResultEntry>,
    /// Every entry as it ended, for the conversation of the order (#565).
    ended: Vec<AiSetEntry>,
    /// What the AI proposed with the entries that lapsed.
    lapsed: Vec<Value>,
}

impl Orchestrator {
    /// The open AI Change Set of the project with its preview; `None` without one.
    pub fn ai_open_set(&self) -> Option<AiOpenSet> {
        let open = self.ai.open_set.as_ref()?;
        self.mesh_store.preview_goes_out(&open.preview_geometry);
        let entries = open
            .set
            .entries()
            .iter()
            .enumerate()
            .filter(|(index, _)| open.decisions[*index].is_none())
            .map(|(index, entry)| {
                let status = if entry.is_valid() {
                    AiEntryStatus::Open
                } else {
                    AiEntryStatus::Blocked
                };
                let shown = entry.shown(status);
                AiOpenEntry {
                    number: number(index),
                    title: shown.title,
                    status,
                    acceptable: entry.is_valid()
                        && entry.depends_on.iter().all(|&earlier| {
                            open.decisions[earlier] == Some(AiEntryStatus::Accepted)
                        }),
                    depends_on: entry
                        .depends_on
                        .iter()
                        .map(|&earlier| number(earlier))
                        .collect(),
                    changes: shown.changes,
                    warnings: shown.warnings,
                    message: shown.message,
                    question: entry.question(),
                    patch: shown.patch,
                }
            })
            .collect();
        Some(AiOpenSet {
            order: open.record.request.clone(),
            entries,
            preview: open.preview.clone(),
        })
    }

    /// Accepts or rejects the entries `numbers` of the open AI Change Set. Accepting applies
    /// them in the order of the set as one Undo Step „KI: <Auftrag gekürzt>“, each checked
    /// again on the project as it is now; an entry is acceptable when it is open and every
    /// entry it depends on is accepted, before or among `numbers`. Rejecting takes them out
    /// of the set, with every entry that depends on them; it changes no file.
    ///
    /// A decision that cannot be made (no open set, an unknown or decided entry, a blocked
    /// one, one whose dependency is open) is a result with [`ChangeStatus::Blocked`] and
    /// changes nothing. An error means there is no open project, the current branch
    /// could not be read (#678; the set stays open), or the kernel could not read or write the
    /// project folder.
    pub fn decide_ai_entries(
        &mut self,
        numbers: &[u32],
        decision: AiDecision,
    ) -> Result<ChangeResult, OrchestratorError> {
        let mut indices: Vec<usize> = numbers
            .iter()
            .map(|&number| (number as usize).wrapping_sub(1))
            .collect();
        indices.sort_unstable();
        indices.dedup();
        if let Err(message) = self.decidable(&indices, decision) {
            return Ok(ChangeResult {
                status: ChangeStatus::Blocked,
                report: Vec::new(),
                message: Some(message),
                notice: self.ai.log_failure.take(),
                state: self.project_state()?,
                entries: Vec::new(),
            });
        }
        let mut open = self.ai.open_set.take().expect("decidable checked the set");
        let mut entries = Vec::new();
        let mut message = None;
        match decision {
            AiDecision::Reject => {
                for index in indices {
                    reject(&mut open, index);
                }
            }
            AiDecision::Accept => {
                let project = self.current_project()?;
                let report = project.report.clone();
                let snapshot = match self.with_id_scheme(project.snapshot.clone()) {
                    Ok(snapshot) => snapshot,
                    Err(error) => {
                        self.ai.open_set = Some(open);
                        return Err(error);
                    }
                };
                open.set
                    .recheck_on(snapshot, &report, &indices, &self.profiler);
                let applied = self.apply_ai_entries(&mut open.set, &indices, &open.record);
                let applied = match applied {
                    Ok(applied) => applied.applied,
                    Err(error) => {
                        self.ai.open_set = Some(open);
                        self.recheck_ai_set();
                        return Err(error);
                    }
                };
                for &index in &applied {
                    open.decisions[index] = Some(AiEntryStatus::Accepted);
                    if let EntryCheck::Valid {
                        entries: kernel, ..
                    } = &open.set.entries()[index].check
                    {
                        entries.extend(kernel.iter().map(ChangeEntry::from));
                    }
                }
                if let Some(&index) = indices.iter().find(|index| !applied.contains(index)) {
                    let entry = open.set.entries()[index].shown(AiEntryStatus::Blocked);
                    message = Some(format!(
                        "Eintrag {} wurde nicht angenommen: {}.",
                        number(index),
                        entry.message.unwrap_or_default()
                    ));
                }
            }
        }
        self.ai.open_set = Some(open);
        self.recheck_ai_set();
        Ok(ChangeResult {
            status: if message.is_none() {
                ChangeStatus::Accepted
            } else {
                ChangeStatus::Blocked
            },
            report: Vec::new(),
            message,
            notice: self.ai.log_failure.take(),
            state: self.project_state()?,
            entries,
        })
    }

    /// Keeps `set`, the AI Change Set of the order `record` in `mode`, as the open one of the
    /// project, checked on the project as it is now. Returns whether it is open: a set
    /// without a valid entry or a question about a lock is finished at once.
    ///
    /// In Approval every entry waits for a decision. In Full Access (#226) the set is applied
    /// and its Provenance Log written already: it is kept only when entries blocked by a lock
    /// for the AI wait for the user's answer; the applied entries count as accepted, the
    /// invalid ones as blocked. Once the questions are answered, a log of their own records
    /// the entries answered (without tokens, which the first log has).
    pub(crate) fn keep_ai_set(
        &mut self,
        set: ChangeSet,
        record: OrderRecord,
        mode: AiMode,
    ) -> bool {
        let full_access = mode == AiMode::FullAccess;
        if full_access && !set.entries().iter().any(SetEntry::is_locked) {
            return false;
        }
        let decisions: Vec<Option<AiEntryStatus>> = set
            .entries()
            .iter()
            .map(|entry| match mode {
                AiMode::FullAccess if entry.is_valid() => Some(AiEntryStatus::Accepted),
                AiMode::FullAccess if !entry.is_locked() => Some(AiEntryStatus::Blocked),
                _ => None,
            })
            .collect();
        let logged = decisions.iter().map(Option::is_some).collect();
        let was_open = set
            .entries()
            .iter()
            .map(|entry| entry.is_valid() || entry.is_locked())
            .collect();
        let record = if full_access {
            OrderRecord {
                repair_attempts: 0,
                tokens: Default::default(),
                ..record
            }
        } else {
            record
        };
        self.ai.open_set = Some(OpenSet {
            record,
            set,
            decisions,
            mode,
            logged,
            was_open,
            preview: AiPreview::default(),
            preview_geometry: Arc::default(),
            meshes: MeshCache::default(),
        });
        self.recheck_ai_set();
        self.ai.open_set.is_some()
    }

    /// Discards the open AI Change Set without a decision, for `lapse`: a new order, or
    /// opening, creating or closing a project (and the Branchwechsel of M8). It lapses (E3):
    /// its Provenance Log is written with the entries still open rejected as lapsed.
    pub(crate) fn discard_ai_set(&mut self, lapse: Lapse) {
        if let Some(open) = self.ai.open_set.take() {
            let finished = open.finished(Some(lapse));
            self.ai_set_finished(finished);
        }
    }

    /// The open project is closed, or another one opened or created: the open AI Change Set
    /// lapses into the Provenance Log of the project it belongs to, and a running order ends
    /// without a change ([`super::run_ai_order`] compares [`super::AiState::project`]).
    pub(crate) fn leave_ai_project(&mut self) {
        self.leave_ai_state(Lapse::ProjectClosed);
    }

    /// The project folder is about to show another state of the project, for `lapse`: the
    /// open AI Change Set lapses into the Provenance Log, and a running order ends without a
    /// change, as when the project is closed.
    pub(crate) fn leave_ai_state(&mut self, lapse: Lapse) {
        self.discard_ai_set(lapse);
        self.ai.project += 1;
        // Told in the next project, it would be about the wrong one.
        self.ai.log_failure = None;
    }

    /// Checks the open entries of the open AI Change Set again on the project as it is now
    /// and builds its preview; a set with no open entry left, valid or waiting for an answer
    /// about a lock (#226), is finished. Every change of the open project calls it.
    pub(crate) fn recheck_ai_set(&mut self) {
        let Some(mut open) = self.ai.open_set.take() else {
            return;
        };
        let Some(project) = self.open_project.as_ref() else {
            return;
        };
        let undecided: Vec<usize> = (0..open.decisions.len())
            .filter(|&index| open.decisions[index].is_none())
            .collect();
        // With the ID-Schema of the branch that is current now, as applying the entries (#544).
        let scheme = self.id_scheme_or_kept(&project.snapshot);
        let snapshot = project.snapshot.clone().with_optional_id_scheme(scheme);
        open.set
            .recheck_on(snapshot, &project.report, &undecided, &self.profiler);
        for &index in &undecided {
            let entry = &open.set.entries()[index];
            open.was_open[index] |= entry.is_valid() || entry.is_locked();
        }
        if !undecided.iter().any(|&index| {
            let entry = &open.set.entries()[index];
            entry.is_valid() || entry.is_locked()
        }) {
            let finished = open.finished(None);
            self.ai_set_finished(finished);
            return;
        }
        self.ai.open_set = Some(open);
        self.redraw_ai_preview();
    }

    /// Builds the preview of the open AI Change Set as the views are shown now, its entries as
    /// last checked: what a view shows of the project it shows of the preview (#593). Nothing
    /// without an open set or an open project.
    pub(crate) fn redraw_ai_preview(&mut self) {
        let Some(project) = self.open_project.as_ref() else {
            return;
        };
        let Some(open) = self.ai.open_set.as_mut() else {
            return;
        };
        open.build_preview(
            self.geometry_engine.as_ref(),
            &self.view_sessions,
            self.renovation_filter.as_deref(),
            &project.id_aliases,
            &self.component_sources,
            project,
            &self.mesh_store,
            &self.profiler,
        );
    }

    /// No entry of an AI Change Set is open any more, or it lapsed: the Provenance Log of the
    /// order is written (#227), and its conversation keeps what became of the entries (#565). If
    /// the log fails, the reason waits in
    /// [`super::AiState::log_failure`] for the next decision, answer or order to tell it.
    fn ai_set_finished(&mut self, finished: FinishedSet) {
        if let Some(place) = &finished.record.place {
            let outcome = SetOutcome::new(place, finished.ended, finished.lapsed);
            self.save_set_outcome(place, outcome);
        }
        if let Err(error) = self.write_ai_provenance(&finished.record, finished.entries) {
            self.ai.log_failure = Some(log_failure(&error));
        }
    }

    /// Whether `decision` can be made over the entries `indices` (sorted) of the open set;
    /// the reason for the user if not.
    fn decidable(&self, indices: &[usize], decision: AiDecision) -> Result<(), String> {
        let Some(open) = &self.ai.open_set else {
            return Err("Es gibt keine offenen Vorschläge der KI.".to_string());
        };
        for &index in indices {
            let Some(entry) = open.set.entries().get(index) else {
                return Err(format!("Es gibt keinen Eintrag {}.", number(index)));
            };
            if open.decisions[index].is_some() {
                return Err(format!(
                    "Über Eintrag {} ist schon entschieden.",
                    number(index)
                ));
            }
            if decision == AiDecision::Reject {
                continue;
            }
            if entry.is_locked() {
                return Err(format!(
                    "Eintrag {} ist für die KI gesperrt: erst einmalig erlauben oder die Sperre \
                     aufheben.",
                    number(index)
                ));
            }
            if !entry.is_valid() {
                return Err(format!(
                    "Eintrag {} ist blockiert und kann nur abgelehnt werden.",
                    number(index)
                ));
            }
            if let Some(&earlier) = entry.depends_on.iter().find(|&&earlier| {
                open.decisions[earlier] != Some(AiEntryStatus::Accepted)
                    && !indices.contains(&earlier)
            }) {
                return Err(format!(
                    "Eintrag {} ist noch nicht annehmbar: erst über Eintrag {} entscheiden.",
                    number(index),
                    number(earlier)
                ));
            }
        }
        Ok(())
    }
}

impl OpenSet {
    /// The set as finished, the entries not logged yet each with its decision. An undecided
    /// entry that was never open is blocked; one that was lapsed (E3): for `lapse` while it
    /// is still open, or because a change of the user made it invalid.
    fn finished(self, lapse: Option<Lapse>) -> FinishedSet {
        let mut entries = Vec::new();
        let mut ended = Vec::new();
        let mut lapsed = Vec::new();
        for (index, entry) in self.set.entries().iter().enumerate() {
            let decided = match self.decisions[index] {
                None if !self.was_open[index] => Some(AiEntryStatus::Blocked),
                decision => decision,
            };
            let results = if let Some(status) = decided {
                ended.push(entry.shown(status));
                result_entries(entry, status)
            } else {
                let reason = match lapse {
                    Some(lapse) if entry.is_valid() || entry.is_locked() => {
                        lapse.reason().to_string()
                    }
                    _ => {
                        let message = entry.shown(AiEntryStatus::Blocked).message;
                        format!(
                            "durch eine Änderung ungültig: {}",
                            message.unwrap_or_default()
                        )
                    }
                };
                ended.push(AiSetEntry {
                    message: Some(reason.clone()),
                    ..entry.shown(AiEntryStatus::Lapsed)
                });
                lapsed.push(entry.proposal.input());
                lapsed_entries(entry, &reason)
            };
            if !self.logged[index] {
                entries.extend(results);
            }
        }
        FinishedSet {
            record: self.record,
            entries,
            ended,
            lapsed,
        }
    }

    /// Builds the preview of the valid ones of the undecided entries, checked on the open
    /// project `project`, its components those of the walls and of the kinds among
    /// `sources`: the floor plans as `sessions` show the views, 3D with the Umbau-Filter
    /// `renovation_filter`, the Override-Regeln with the ID aliases of the project.
    // The Mesh-Store and the profiler come on top of everything the scenes are made of.
    #[allow(clippy::too_many_arguments)]
    fn build_preview(
        &mut self,
        engine: &dyn GeometryEngine,
        sessions: &ViewSessions,
        renovation_filter: Option<&str>,
        id_aliases: &[project_kernel::IdAlias],
        sources: &ComponentSources,
        project: &OpenProject,
        mesh_store: &MeshStore,
        profiler: &Profiler,
    ) {
        let scenes = &project.scenes;
        let undecided: Vec<usize> = (0..self.decisions.len())
            .filter(|&index| self.decisions[index].is_none())
            .collect();
        let mut proposed = Proposed::by(self.set.entries(), &undecided);
        let after: ProjectSnapshot = self
            .set
            .checked_snapshot(profiler)
            .expect("an open set is checked")
            .clone();
        proposed.mark_hosts([&after, &project.snapshot]);
        let after = self.meshes.scenes(
            &StatePainter {
                engine,
                sources,
                views: sessions.plans(&after, id_aliases),
                renovation: RenovationDisplay::of(&after, renovation_filter),
                view: None,
                mesh_store,
                profiler,
            },
            &after,
            &profiler.derived(&after, Some((&project.snapshot, &project.derived))),
            Progress::none(),
        );
        proposed.mark_partners([&after, scenes]);
        let deleted = |id: &str| proposed.deleted(id);
        // The preview of a view from its scene after and before the entries.
        let preview_of = |scene: &StoreyScene, before: Option<&StoreyScene>| {
            let mut preview = only(scene, &|id| proposed.in_plan(id));
            if let Some(before) = before {
                let hidden = proposed.hidden(before, scene, &after);
                let gone = only(before, &|id| {
                    let hidden = hidden.contains(id).then_some(AiProposed::Hidden);
                    deleted(id).or(hidden)
                });
                preview.meshes.extend(gone.meshes);
                preview.walls.extend(gone.walls);
                preview.cut_polygons.extend(gone.cut_polygons);
                preview.outlines.extend(gone.outlines);
                preview.lines.extend(gone.lines);
                let gone_keys = gone.plan_keys.into_iter().flatten();
                preview.plan_keys.get_or_insert_default().extend(gone_keys);
            }
            preview
        };
        self.preview = AiPreview {
            scenes: after
                .per_storey
                .iter()
                .map(|scene| {
                    let mut before = scenes.per_storey.iter();
                    preview_of(
                        scene,
                        before.find(|before| before.storey_id == scene.storey_id),
                    )
                })
                .collect(),
            view_scenes: after
                .per_view
                .iter()
                .map(|view| {
                    let mut before = scenes.per_view.iter();
                    let before = before.find(|before| before.view_id == view.view_id);
                    ViewScene {
                        view_id: view.view_id.clone(),
                        scene: preview_of(&view.scene, before.map(|before| &before.scene)),
                        scene_below: None,
                    }
                })
                .collect(),
            all_storeys_scene: {
                let mut meshes = marked(&after.all_storeys.meshes, &|id| proposed.in_model(id));
                meshes.extend(marked(&scenes.all_storeys.meshes, &deleted));
                let mut surfaces = after.all_storeys.surfaces.clone();
                for surface in &scenes.all_storeys.surfaces {
                    if !surfaces.contains(surface) {
                        surfaces.push(surface.clone());
                    }
                }
                AllStoreysScene {
                    meshes,
                    surfaces,
                    ..AllStoreysScene::default()
                }
            },
        };
        // A view may show components 3D does not, with a Layer Combination or Umbau-Filter of
        // its own.
        let views = self.preview.view_scenes.iter().map(|view| &view.scene);
        let of_plans = self.preview.scenes.iter().chain(views);
        let in_model = &self.preview.all_storeys_scene.meshes;
        self.preview_geometry = Arc::new(SceneGeometry::from_scenes(
            in_model
                .iter()
                .chain(of_plans.flat_map(|scene| &scene.meshes)),
            [&after.geometry, &scenes.geometry],
        ));
    }
}

/// What the valid ones of the undecided entries do to the components, by their IDs.
struct Proposed {
    /// To a component itself, and to the hosts of it.
    changed: BTreeMap<String, AiProposed>,
    /// Those a View Override draws anew (#596): only their floor plans change.
    redrawn: BTreeSet<String>,
}

impl Proposed {
    /// What the valid ones of the entries `undecided` do: a component created by one of them
    /// stays created whatever comes after, unless deleted again; changed and then deleted is
    /// deleted.
    fn by(entries: &[SetEntry], undecided: &[usize]) -> Self {
        let mut changed = BTreeMap::new();
        let mut redrawn = BTreeSet::new();
        for &index in undecided {
            let EntryCheck::Valid { entries, .. } = &entries[index].check else {
                continue;
            };
            for change in entries {
                if let Some(component) = overridden_component(change) {
                    redrawn.insert(component.to_string());
                    continue;
                }
                let id = change.entity_id().to_string();
                match (changed.get(&id), change.operation()) {
                    (Some(AiProposed::Created), KernelOperation::Deleted) => {
                        changed.remove(&id);
                    }
                    (Some(AiProposed::Created), _) => {}
                    (_, KernelOperation::Created) => {
                        changed.insert(id, AiProposed::Created);
                    }
                    (_, KernelOperation::Updated) => {
                        changed.insert(id, AiProposed::Updated);
                    }
                    (_, KernelOperation::Deleted) => {
                        changed.insert(id, AiProposed::Deleted);
                    }
                }
            }
        }
        Self { changed, redrawn }
    }

    /// Marks the hosts of the proposed components in `snapshots` (after and before), up to the
    /// topmost Block, changed, unless they are proposed themselves: what sits in a component
    /// changes it, as a window the hole in its wall, so the preview shows them as they would be
    /// (Story 32, #649). One only drawn anew changes no host.
    fn mark_hosts(&mut self, snapshots: [&ProjectSnapshot; 2]) {
        let hosts = snapshots.map(|snapshot| {
            let ids = self.changed.keys().map(String::as_str);
            host_references(snapshot, ids)
        });
        for host in hosts.into_iter().flatten() {
            self.changed.entry(host).or_insert(AiProposed::Updated);
        }
    }

    /// Marks the partner walls of the proposed corner windows among the openings of `scenes`
    /// (after and before) changed, unless they are proposed themselves: the hole goes through
    /// them too.
    fn mark_partners(&mut self, scenes: [&ProjectScenes; 2]) {
        let partners: Vec<String> = scenes
            .iter()
            .flat_map(|scenes| {
                let in_plans = scenes
                    .per_storey
                    .iter()
                    .chain(scenes.per_view.iter().map(|view| &view.scene))
                    .flat_map(|scene| scene.openings.iter().flatten());
                in_plans.chain(&scenes.all_storeys.plan_hidden_openings)
            })
            .filter(|opening| self.changed.contains_key(&opening.entity_id))
            .filter_map(|opening| Some(opening.corner.as_ref()?.partner_id.clone()))
            .collect();
        for partner in partners {
            self.changed.entry(partner).or_insert(AiProposed::Updated);
        }
    }

    /// The mark in 3D of the component `id` as it is after the entries.
    fn in_model(&self, id: &str) -> Option<AiProposed> {
        self.changed
            .get(id)
            .copied()
            .filter(|&mark| mark != AiProposed::Deleted)
    }

    /// The mark in a floor plan of the component `id` as it is after the entries: one drawn anew
    /// is changed, if nothing else happens to it.
    fn in_plan(&self, id: &str) -> Option<AiProposed> {
        let redrawn = || self.redrawn.contains(id).then_some(AiProposed::Updated);
        self.in_model(id).or_else(redrawn)
    }

    /// The mark of the component `id` as it is now, if the entries delete it.
    fn deleted(&self, id: &str) -> Option<AiProposed> {
        let mark = self.changed.get(id).copied();
        mark.filter(|&mark| mark == AiProposed::Deleted)
    }

    /// The components the entries hide in a floor plan, which is `before` now and `after` them:
    /// those they change or draw anew and the windows and doors in such a wall, unless they are
    /// deleted or stand in the plan of another Storey of `all` after them.
    fn hidden(
        &self,
        before: &StoreyScene,
        after: &StoreyScene,
        all: &ProjectScenes,
    ) -> BTreeSet<String> {
        let shown: BTreeSet<&str> = all
            .per_storey
            .iter()
            .filter(|scene| scene.storey_id != before.storey_id)
            .chain([after])
            .flat_map(components_in)
            .collect();
        let host_of = |id: &str| {
            let mut openings = before.openings.iter().flatten();
            openings
                .find(|opening| opening.entity_id == id)
                .map(|opening| opening.host_id.as_str())
        };
        components_in(before)
            .filter(|id| !shown.contains(id) && self.deleted(id).is_none())
            .filter(|id| {
                self.in_plan(id).is_some()
                    || host_of(id).is_some_and(|host| self.in_plan(host).is_some())
            })
            .map(str::to_string)
            .collect()
    }
}

/// The components the floor plan `scene` shows, some more than once.
fn components_in(scene: &StoreyScene) -> impl Iterator<Item = &str> {
    let meshes = scene.meshes.iter().map(|mesh| mesh.entity_id.as_str());
    let walls = scene.walls.iter().map(|wall| wall.entity_id.as_str());
    let slabs = scene.slabs.iter().flatten();
    let openings = scene.openings.iter().flatten();
    let stairs = scene.stairs.iter().flatten();
    meshes
        .chain(walls)
        .chain(slabs.map(|slab| slab.entity_id.as_str()))
        .chain(openings.map(|opening| opening.entity_id.as_str()))
        .chain(stairs.map(|stair| stair.entity_id.as_str()))
}

/// `scene` with only the components `mark` gives a mark, its walls and meshes marked.
fn only(scene: &StoreyScene, mark: &dyn Fn(&str) -> Option<AiProposed>) -> StoreyScene {
    let mut scene = scene.clone();
    scene.meshes = marked(&scene.meshes, mark);
    scene.walls.retain_mut(|wall| {
        wall.proposed = mark(&wall.entity_id);
        wall.proposed.is_some()
    });
    scene
        .cut_polygons
        .retain(|polygon| mark(&polygon.entity_id).is_some());
    scene
        .outlines
        .retain(|outline| mark(&outline.entity_id).is_some());
    scene.lines.retain(|line| mark(&line.entity_id).is_some());
    if let Some(keys) = &mut scene.plan_keys {
        keys.retain(|key| mark(&key.entity_id).is_some());
    }
    scene
}

/// The meshes among `meshes` that `mark` gives a mark, themselves or a promoted detail in them
/// (#646), each and its details marked.
fn marked(
    meshes: &[crate::SceneMesh],
    mark: &dyn Fn(&str) -> Option<AiProposed>,
) -> Vec<crate::SceneMesh> {
    meshes
        .iter()
        .filter_map(|mesh| {
            mesh.components().find_map(mark)?;
            let mut mesh = mesh.clone();
            mesh.proposed = mark(&mesh.entity_id);
            for part in mesh.parts.iter_mut().flatten() {
                part.proposed = mark(&part.entity_id);
            }
            Some(mesh)
        })
        .collect()
}

/// Rejects the entry `index` of `open` and every undecided one that depends on it, also
/// through others.
fn reject(open: &mut OpenSet, index: usize) {
    open.decisions[index] = Some(AiEntryStatus::Rejected);
    for later in index + 1..open.decisions.len() {
        if open.decisions[later].is_none()
            && open.set.entries()[later]
                .depends_on
                .iter()
                .any(|&earlier| open.decisions[earlier] == Some(AiEntryStatus::Rejected))
        {
            open.decisions[later] = Some(AiEntryStatus::Rejected);
        }
    }
}

/// The number of the entry `index`, from 1.
pub(super) fn number(index: usize) -> u32 {
    u32::try_from(index + 1).unwrap_or(u32::MAX)
}
