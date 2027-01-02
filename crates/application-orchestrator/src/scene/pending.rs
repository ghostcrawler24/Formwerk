//! What of the scenes is computed now and what comes later (#667, ADR 0024): first the floor plans
//! the App shows, without waiting for a body, then the others and the bodies, piece by piece
//! (`pending_scenes.rs` of the crate). What is missing stands in the state all the same, as far as
//! it needs no computing, and is named as pending, so that it is never taken for empty.

use project_kernel::Storey;
use serde::Serialize;

use super::display_change::ScenePlace;

/// What of the scenes is computed now.
#[derive(Clone, Copy)]
pub(crate) enum Asked<'a> {
    /// All floor plans and all bodies.
    Everything,
    /// The floor plan of the Storey with this ID alone, with the bodies on it: the scenes have
    /// nothing else, e.g. for a commit of which a view shows one Storey.
    Storey(&'a str),
    /// These floor plans and no body. What of the rest is in memory is there as well, the others
    /// are pending.
    Plans(&'a [ScenePlace]),
}

impl<'a> Asked<'a> {
    /// The floor plans `plans` now and the rest later; without them everything.
    pub(crate) fn now(plans: Option<&'a [ScenePlace]>) -> Self {
        plans.map_or(Self::Everything, Self::Plans)
    }

    /// The ID of the only Storey asked for.
    pub(super) fn only_storey(self) -> Option<&'a str> {
        match self {
            Self::Storey(id) => Some(id),
            Self::Everything | Self::Plans(_) => None,
        }
    }
}

/// What of the scenes of a state is not computed yet (#667).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct PendingScenes {
    /// The floor plans without their pieces, in the order of `ProjectState`. Each stands in the state
    /// all the same, with its walls, slabs, openings, stairs and `parts`, but without meshes and
    /// tables.
    pub plans: Vec<ScenePlace>,
    /// Whether bodies are missing: the meshes and geometry hints there are are those of the bodies
    /// built so far.
    pub model: bool,
    /// How many bodies are missing, 0 without `model`: it falls with every step of
    /// [`crate::Orchestrator::draw_pending`] that builds bodies, also where nothing is drawn otherwise
    /// yet.
    pub bodies: u32,
}

impl PendingScenes {
    /// The floor plans `plans` and `bodies` bodies, if anything is missing.
    pub(super) fn of(plans: Vec<ScenePlace>, bodies: usize) -> Option<Self> {
        let pending = Self {
            plans,
            model: bodies > 0,
            bodies: bodies as u32,
        };
        pending.if_any()
    }

    /// This, if anything is missing.
    fn if_any(self) -> Option<Self> {
        (self.model || !self.plans.is_empty()).then_some(self)
    }

    /// What is still missing once the Saved View `view_id` is closed.
    pub(crate) fn without_view(mut self, view_id: &str) -> Option<Self> {
        self.plans.retain(|place| match place {
            ScenePlace::View(id) | ScenePlace::BelowView(id) => id != view_id,
            ScenePlace::Storey(_) | ScenePlace::BelowStorey(_) => true,
        });
        self.if_any()
    }
}

impl ScenePlace {
    /// The place where the scene of this floor plan stands: this one if it `has` a scene. What
    /// shows through has one only where it is drawn otherwise; else it is the floor plan of the
    /// Storey below that of `storeys`, for a Saved View below `storey_of_view`. `None` if there is
    /// no such floor plan.
    pub(crate) fn with_scene<'v>(
        &self,
        storeys: &[Storey],
        storey_of_view: impl Fn(&str) -> Option<&'v str>,
        has: impl Fn(&Self) -> bool,
    ) -> Option<Self> {
        if has(self) {
            return Some(self.clone());
        }
        let above = match self {
            Self::BelowStorey(id) => id.as_str(),
            Self::BelowView(id) => storey_of_view(id)?,
            Self::Storey(_) | Self::View(_) => return None,
        };
        let above = storeys.iter().find(|storey| storey.id() == above)?;
        let below = storey_below(storeys, above)?;
        Some(Self::Storey(below.id().to_string()))
    }
}

/// The Storey of `storeys` directly below `storey` by elevation, whatever their order; `None` for
/// the lowest.
pub(super) fn storey_below<'s>(storeys: &'s [Storey], storey: &Storey) -> Option<&'s Storey> {
    storeys
        .iter()
        .filter(|other| other.elevation() < storey.elevation())
        .reduce(|highest, other| {
            if other.elevation() > highest.elevation() {
                other
            } else {
                highest
            }
        })
}
