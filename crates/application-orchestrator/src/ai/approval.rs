//! Approval (#223): the AI Change Set of an order stays open, one per project, until the user
//! has decided over each entry. Its valid open entries make a preview: the scenes of the
//! project as they would be after them, with only the components they create, change or
//! delete, each marked `proposed`; a deleted one comes from the scenes of the project as it
//! is. *Annehmen* applies entries through „Änderung anwenden“ with the Herkunft KI, one Undo
//! Step „KI: <Auftrag gekürzt>“ per decision; *Ablehnen* takes them out of the set, with the
//! entries that depend on them. An entry is acceptable only once every entry it depends on
//! is accepted.
//!
//! Every reload of the project checks the open entries again on the project as it is now
//! ([`Orchestrator::recheck_ai_set`]): an entry a change of the user makes invalid is
//! blocked, without a new request to the AI. Opening, creating or closing a project and a new
//! order discard the set. Once no entry is open (each accepted, rejected or blocked), the
//! set is finished ([`Orchestrator::ai_set_finished`]).

use std::collections::BTreeMap;

use geometry::GeometryEngine;
use project_kernel::{ChangeOperation as KernelOperation, ProjectSnapshot};
use serde::{Deserialize, Serialize};

use super::change_set::{AiEntryChange, AiEntryStatus, ChangeSet, EntryCheck, SetEntry};
use crate::plan_pen_sets::PlanPenSets;
use crate::scene::{ProjectScenes, WallMeshes};
use crate::{
    AllStoreysScene, ChangeEntry, ChangeResult, ChangeStatus, Orchestrator, OrchestratorError,
    StoreyScene,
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
    /// What the AI proposed, by the name of the command, e.g. „Wand anlegen“.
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
}

/// What the entries of an open AI Change Set do to a component, as the preview marks it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum AiProposed {
    Created,
    Updated,
    Deleted,
}

/// The preview of an open AI Change Set: the scenes of the project after its open entries,
/// with only the components they create, change or delete, every wall and mesh of them
/// with `proposed`. A deleted component is shown as it is now. The views draw it over the
/// scenes of the project, highlighted; it is not selectable.
#[derive(Debug, Clone, Default, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AiPreview {
    /// One scene per Storey of the project after the entries, in their order.
    pub scenes: Vec<StoreyScene>,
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
    order_text: String,
    set: ChangeSet,
    /// Per entry: `Accepted`, `Rejected`, or `None` while not decided.
    decisions: Vec<Option<AiEntryStatus>>,
    preview: AiPreview,
    /// The display meshes of the preview, apart from those of the project.
    meshes: WallMeshes,
}

/// An AI Change Set over all of whose entries the user decided, for the Provenance Log
/// (#227).
#[allow(dead_code)] // Read by the Provenance Log (#227).
pub(crate) struct FinishedSet {
    pub(crate) order_text: String,
    /// Every entry in the order the AI proposed them, with its decision.
    pub(crate) entries: Vec<FinishedEntry>,
}

/// An entry of a [`FinishedSet`].
#[allow(dead_code)] // Read by the Provenance Log (#227).
pub(crate) struct FinishedEntry {
    /// Its Change Entries as applied, or as proposed when rejected; none when blocked.
    pub(crate) changes: Vec<AiEntryChange>,
    /// `Accepted`, `Rejected` or `Blocked`.
    pub(crate) decision: AiEntryStatus,
    /// Why it is blocked: the kernel's message.
    pub(crate) message: Option<String>,
}

impl Orchestrator {
    /// The open AI Change Set of the project with its preview; `None` without one.
    pub fn ai_open_set(&self) -> Option<AiOpenSet> {
        let open = self.ai.open_set.as_ref()?;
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
                }
            })
            .collect();
        Some(AiOpenSet {
            order: open.order_text.clone(),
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
    /// changes nothing. An error means there is no open project, or the kernel could not
    /// read or write the project folder.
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
                notice: None,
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
                let snapshot = self.current_project()?.snapshot.clone();
                open.set.recheck_on(snapshot, &indices);
                let applied = self.apply_ai_entries(&mut open.set, &indices, &open.order_text);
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
            notice: None,
            state: self.project_state()?,
            entries,
        })
    }

    /// Keeps `set`, the AI Change Set of the order `order_text` in Approval, as the open one
    /// of the project, checked on the project as it is now. Returns whether it is open: a set
    /// without a valid entry is finished at once.
    pub(crate) fn keep_ai_set(&mut self, set: ChangeSet, order_text: &str) -> bool {
        let decisions = vec![None; set.entries().len()];
        self.ai.open_set = Some(OpenSet {
            order_text: order_text.to_string(),
            set,
            decisions,
            preview: AiPreview::default(),
            meshes: WallMeshes::default(),
        });
        self.recheck_ai_set();
        self.ai.open_set.is_some()
    }

    /// Discards the open AI Change Set without a decision: opening, creating or closing a
    /// project, a new order (and the Branchwechsel of M8).
    pub(crate) fn discard_ai_set(&mut self) {
        self.ai.open_set = None;
    }

    /// Checks the open entries of the open AI Change Set again on the project as it is now
    /// and builds its preview; a set with no open entry left is finished. Every reload of
    /// the project calls it.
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
        open.set.recheck_on(project.snapshot.clone(), &undecided);
        if !undecided
            .iter()
            .any(|&index| open.set.entries()[index].is_valid())
        {
            let finished = open.finished();
            self.ai_set_finished(finished);
            return;
        }
        open.build_preview(
            self.geometry_engine.as_ref(),
            &self.plan_pen_sets,
            &project.scenes,
            &undecided,
        );
        self.ai.open_set = Some(open);
    }

    /// The user decided over every entry of an AI Change Set: here the Provenance Log of the
    /// order is written (#227).
    fn ai_set_finished(&mut self, finished: FinishedSet) {
        let _ = finished;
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
    /// The set as finished: each entry with its decision, an undecided one as blocked.
    fn finished(self) -> FinishedSet {
        let entries = self
            .set
            .entries()
            .iter()
            .zip(&self.decisions)
            .map(|(entry, decision)| {
                let decision = decision.unwrap_or(AiEntryStatus::Blocked);
                let shown = entry.shown(decision);
                FinishedEntry {
                    changes: shown.changes,
                    decision,
                    message: shown.message,
                }
            })
            .collect();
        FinishedSet {
            order_text: self.order_text,
            entries,
        }
    }

    /// Builds the preview of the valid ones of the entries `undecided`, checked on the
    /// project with the scenes `scenes`.
    fn build_preview(
        &mut self,
        engine: &dyn GeometryEngine,
        pen_sets: &PlanPenSets,
        scenes: &ProjectScenes,
        undecided: &[usize],
    ) {
        let proposed = proposed(self.set.entries(), undecided);
        let after: ProjectSnapshot = self
            .set
            .checked_snapshot()
            .expect("the set was just checked")
            .clone();
        let after = self.meshes.scenes(engine, &after, pen_sets);
        let shown = |id: &str| match proposed.get(id) {
            Some(AiProposed::Deleted) | None => None,
            Some(&kind) => Some(kind),
        };
        let deleted = |id: &str| {
            (proposed.get(id) == Some(&AiProposed::Deleted)).then_some(AiProposed::Deleted)
        };
        self.preview = AiPreview {
            scenes: after
                .per_storey
                .iter()
                .map(|scene| {
                    let mut preview = only(scene, &shown);
                    if let Some(before) = scenes
                        .per_storey
                        .iter()
                        .find(|before| before.storey_id == scene.storey_id)
                    {
                        let gone = only(before, &deleted);
                        preview.meshes.extend(gone.meshes);
                        preview.walls.extend(gone.walls);
                        preview.cut_polygons.extend(gone.cut_polygons);
                        preview.outlines.extend(gone.outlines);
                        preview.lines.extend(gone.lines);
                    }
                    preview
                })
                .collect(),
            all_storeys_scene: {
                let mut meshes = marked(&after.all_storeys.meshes, &shown);
                meshes.extend(marked(&scenes.all_storeys.meshes, &deleted));
                let mut surfaces = after.all_storeys.surfaces.clone();
                for surface in &scenes.all_storeys.surfaces {
                    if !surfaces.contains(surface) {
                        surfaces.push(surface.clone());
                    }
                }
                AllStoreysScene { meshes, surfaces }
            },
        };
    }
}

/// What the valid ones of the entries `undecided` do to each component, by its ID: created
/// by one of them stays created whatever comes after, unless deleted again; changed and then
/// deleted is deleted.
fn proposed(entries: &[SetEntry], undecided: &[usize]) -> BTreeMap<String, AiProposed> {
    let mut proposed = BTreeMap::new();
    for &index in undecided {
        let EntryCheck::Valid { entries, .. } = &entries[index].check else {
            continue;
        };
        for change in entries {
            let id = change.entity_id().to_string();
            match (proposed.get(&id), change.operation()) {
                (Some(AiProposed::Created), KernelOperation::Deleted) => {
                    proposed.remove(&id);
                }
                (Some(AiProposed::Created), _) => {}
                (_, KernelOperation::Created) => {
                    proposed.insert(id, AiProposed::Created);
                }
                (_, KernelOperation::Updated) => {
                    proposed.insert(id, AiProposed::Updated);
                }
                (_, KernelOperation::Deleted) => {
                    proposed.insert(id, AiProposed::Deleted);
                }
            }
        }
    }
    proposed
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
    scene
}

/// The meshes among `meshes` that `mark` gives a mark, marked.
fn marked(
    meshes: &[crate::SceneMesh],
    mark: &dyn Fn(&str) -> Option<AiProposed>,
) -> Vec<crate::SceneMesh> {
    meshes
        .iter()
        .filter_map(|mesh| {
            let proposed = mark(&mesh.entity_id)?;
            Some(crate::SceneMesh {
                proposed: Some(proposed),
                ..mesh.clone()
            })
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
fn number(index: usize) -> u32 {
    u32::try_from(index + 1).unwrap_or(u32::MAX)
}
