//! How the floor plan draws each component beside what its pieces say (#587): the one place
//! with the order of what changes the drawing, stage by stage: Pen Set, Umbau-Filter,
//! Override-Regeln (#590); the View Override (#591) follows them here. A later stage goes
//! before an earlier one, field by field, and among the rules a later rule before an earlier
//! one. It never touches a component or its geometry. What the stages hide is in
//! `visibility.rs`.

use std::collections::BTreeMap;

use project_kernel::{
    Appearance, IdAlias, OverrideRule, ProjectSnapshot, RENOVATION_PLAN_COLORS,
    colors_by_renovation_status, renovation_plan_status, select_by_criteria,
};

use super::source::ComponentSource;
use super::types::SceneAppearance;
use crate::criteria::with_record_id;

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

/// The Override-Regeln switched on (#590), as the open project has them, in their order. A scene
/// of another state (a commit, a branch) goes by them too: their criteria are evaluated in the
/// state drawn.
#[derive(Default)]
pub(crate) struct RuleDisplay {
    rules: Vec<OverrideRule>,
    /// The IDs a criterion may name an object by beside the one of its record (#461).
    aliases: Vec<IdAlias>,
}

impl RuleDisplay {
    /// Those of the rules `chosen` of `snapshot`, see [`project_kernel::override_rules`].
    pub(crate) fn of(snapshot: &ProjectSnapshot, chosen: &[String], aliases: &[IdAlias]) -> Self {
        Self {
            rules: project_kernel::override_rules(snapshot, chosen),
            aliases: aliases.to_vec(),
        }
    }

    /// What the rules say of each component of `snapshot` they hit, by its ID: the criteria of
    /// each rule are evaluated once for the whole state. Criteria that are not valid (a
    /// Validation Error names them) hit nothing.
    pub(crate) fn looks(&self, snapshot: &ProjectSnapshot) -> BTreeMap<String, Appearance> {
        let mut looks: BTreeMap<String, Appearance> = BTreeMap::new();
        for rule in &self.rules {
            let criteria: Vec<_> = rule
                .criteria
                .iter()
                .map(|criterion| with_record_id(criterion.clone(), &self.aliases, snapshot))
                .collect();
            for id in select_by_criteria(snapshot, &criteria, None).unwrap_or_default() {
                overlay(looks.entry(id).or_default(), &rule.appearance);
            }
        }
        looks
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
    if upper.fill.is_some() {
        lower.fill.clone_from(&upper.fill);
    }
    lower.visible = upper.visible.or(lower.visible);
}

/// The look of each of `components` drawn with the Pen Set `pen_set_id`, the Umbau-Filter
/// `renovation` and what the Override-Regeln say of it, `looks` ([`RuleDisplay::looks`]), by its
/// ID; a component without the field of the Renovation Status is new.
pub(super) fn component_appearances(
    snapshot: &ProjectSnapshot,
    pen_set_id: Option<&str>,
    renovation: &RenovationDisplay,
    looks: &BTreeMap<String, Appearance>,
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
            if let Some(rules) = looks.get(id) {
                overlay(&mut appearance, rules);
            }
            (id.to_string(), appearance)
        })
        .collect()
}

/// The colours and fills of `appearances` for the scene, by component ID; `None` without any.
pub(super) fn scene_appearances(
    appearances: &BTreeMap<String, Appearance>,
) -> Option<Vec<SceneAppearance>> {
    let drawn: Vec<SceneAppearance> = appearances
        .iter()
        .filter(|(_, appearance)| appearance.color.is_some() || appearance.fill.is_some())
        .map(|(entity_id, appearance)| SceneAppearance {
            entity_id: entity_id.clone(),
            color: appearance.color.clone(),
            fill: appearance.fill.clone(),
        })
        .collect();
    (!drawn.is_empty()).then_some(drawn)
}
