//! How the floor plan draws each component beside what its pieces say (#587): the one place
//! with the order of what changes the drawing, stage by stage: Pen Set, Umbau-Filter; the
//! Override-Regeln (#590) and the View Override (#591) follow them here. A later stage goes
//! before an earlier one, field by field. It never touches a component or its geometry.

use std::collections::BTreeMap;

use project_kernel::{
    Appearance, ProjectSnapshot, RENOVATION_PLAN_COLORS, colors_by_renovation_status,
    renovation_plan_status,
};

use super::source::ComponentSource;
use super::types::SceneAppearance;

/// What the Umbau-Filter chosen in the open project does: which Renovation Statuses it hides
/// and how it draws each. A scene of another state (a commit, a branch) goes by it too.
#[derive(Default)]
pub(crate) struct RenovationDisplay {
    pub(crate) hidden: Vec<&'static str>,
    appearances: Vec<(&'static str, Appearance)>,
}

impl RenovationDisplay {
    /// That of the filter `chosen` of `snapshot`, see [`project_kernel::renovation_filter`].
    pub(crate) fn of(snapshot: &ProjectSnapshot, chosen: Option<&str>) -> Self {
        Self {
            hidden: project_kernel::hidden_renovation_statuses(snapshot, chosen),
            appearances: project_kernel::renovation_filter_appearances(snapshot, chosen),
        }
    }
}

/// Puts `upper` on `lower`, field by field; a pen brings its own colour, so it takes the place
/// of the colour below.
fn overlay(lower: &mut Appearance, upper: &Appearance) {
    if upper.pen.is_some() {
        lower.pen = upper.pen;
        lower.color = None;
    }
    if upper.color.is_some() {
        lower.color.clone_from(&upper.color);
    }
    if upper.line_type.is_some() {
        lower.line_type.clone_from(&upper.line_type);
    }
}

/// The look of each of `components` drawn with the Pen Set `pen_set_id` and the Umbau-Filter
/// `renovation`, by its ID; a component without the field of the Renovation Status is new.
pub(super) fn component_appearances(
    snapshot: &ProjectSnapshot,
    pen_set_id: Option<&str>,
    renovation: &RenovationDisplay,
    components: &[&dyn ComponentSource],
) -> BTreeMap<String, Appearance> {
    // „Umbau“ draws by the Renovation Status (#327).
    let by_status = colors_by_renovation_status(snapshot, pen_set_id);
    components
        .iter()
        .map(|component| {
            let id = component.entity_id();
            let status = renovation_plan_status(snapshot, id);
            let mut appearance = Appearance {
                color: RENOVATION_PLAN_COLORS
                    .iter()
                    .find(|(of, _)| by_status && *of == status)
                    .map(|(_, color)| color.to_string()),
                ..Appearance::default()
            };
            if let Some((_, filter)) = renovation.appearances.iter().find(|(of, _)| *of == status) {
                overlay(&mut appearance, filter);
            }
            (id.to_string(), appearance)
        })
        .collect()
}

/// The colours of `appearances` for the scene, by component ID; `None` without any.
pub(super) fn scene_appearances(
    appearances: &BTreeMap<String, Appearance>,
) -> Option<Vec<SceneAppearance>> {
    let colors: Vec<SceneAppearance> = appearances
        .iter()
        .filter_map(|(entity_id, appearance)| {
            Some(SceneAppearance {
                entity_id: entity_id.clone(),
                color: appearance.color.clone()?,
            })
        })
        .collect();
    (!colors.is_empty()).then_some(colors)
}
