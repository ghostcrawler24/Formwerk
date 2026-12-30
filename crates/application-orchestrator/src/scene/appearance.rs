//! How the floor plan draws each component beside what its pieces say (#587): the one place
//! with the order of what changes the drawing, stage by stage: Pen Set, Umbau-Filter,
//! Override-Regeln (#590), View Overrides (#591). A later stage goes before an earlier one,
//! field by field, and among the rules a later rule before an earlier one. It never touches a
//! component or its geometry. What the stages hide is in `visibility.rs`.

use std::collections::BTreeMap;

use project_kernel::{
    Appearance, IdAlias, OverrideRule, ProjectSnapshot, RENOVATION_PLAN_COLORS,
    colors_by_renovation_status, renovation_plan_status, select_by_criteria,
    view_override_appearances,
};
use serde_json::Value;

use super::source::ComponentSource;
use super::types::SceneAppearance;
use crate::criteria::with_record_id;

/// What an Umbau-Filter of the open project does: which Renovation Statuses it hides and how it
/// draws each. A scene of another state (a commit, a branch) goes by it too. By default nothing.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct RenovationDisplay {
    pub(crate) hidden: Vec<&'static str>,
    appearances: Vec<(&'static str, Appearance)>,
}

impl RenovationDisplay {
    /// That of the filter `chosen` of `snapshot`, see [`project_kernel::renovation_filter`].
    pub(crate) fn of(snapshot: &ProjectSnapshot, chosen: Option<&str>) -> Self {
        project_kernel::renovation_filter(snapshot, chosen)
            .map(|filter| Self::of_filter(filter.json()))
            .unwrap_or_default()
    }

    /// That of `filter`, the fields of an Umbau-Filter.
    pub(crate) fn of_filter(filter: &Value) -> Self {
        Self {
            hidden: project_kernel::statuses_hidden_by(filter),
            appearances: project_kernel::renovation_filter_appearances(filter),
        }
    }
}

/// What a floor plan is drawn by after the Umbau-Filter: the Override-Regeln switched on (#590),
/// as the open project has them, in their order, and the View Overrides (#591). A scene of another
/// state (a commit, a branch) goes by the same rules, whose criteria are evaluated in the state
/// drawn, and by the View Overrides that state has itself. The default draws by none, as a merge
/// does, which shows everything.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct OverrideDisplay {
    rules: Vec<OverrideRule>,
    /// The IDs a criterion may name an object by beside the one of its record (#461); none
    /// without a rule.
    aliases: Vec<IdAlias>,
    /// Whether the View Overrides draw.
    view_overrides: bool,
}

/// What an [`OverrideDisplay`] says of the components of a state.
#[derive(Default)]
pub(crate) struct Looks {
    /// The look of each component one of them names, by its ID.
    by_component: BTreeMap<String, Appearance>,
    /// Whether the plan shows a component, by its ID, where its View Override says so.
    shown_by_view: BTreeMap<String, bool>,
}

/// What the overrides say in 3D: nothing.
pub(crate) static NO_LOOKS: Looks = Looks {
    by_component: BTreeMap::new(),
    shown_by_view: BTreeMap::new(),
};

impl Looks {
    pub(super) fn of(&self, id: &str) -> Option<&Appearance> {
        self.by_component.get(id)
    }

    /// Whether the View Override of the component `id` shows it, if it says so.
    pub(super) fn shown_by_view(&self, id: &str) -> Option<bool> {
        self.shown_by_view.get(id).copied()
    }
}

impl OverrideDisplay {
    /// The `rules` of a view, see [`project_kernel::SavedViewSettings::applied_rules`], and the
    /// View Overrides.
    pub(crate) fn of(rules: Vec<OverrideRule>, aliases: &[IdAlias]) -> Self {
        let aliases = if rules.is_empty() {
            Vec::new()
        } else {
            aliases.to_vec()
        };
        Self {
            rules,
            aliases,
            view_overrides: true,
        }
    }

    /// The same Override-Regeln without the View Overrides.
    pub(crate) fn without_view_overrides(&self) -> Self {
        Self {
            view_overrides: false,
            ..self.clone()
        }
    }

    /// What they say of the components of `snapshot`: the criteria of each rule are evaluated
    /// once for the whole state, and the View Overrides are gone through once. Criteria that
    /// are not valid (a Validation Error names them) hit nothing. A component is drawn in the
    /// floor plan of one Storey only, so the look by its ID is that of one View.
    pub(crate) fn looks(&self, snapshot: &ProjectSnapshot) -> Looks {
        let mut looks = Looks::default();
        for rule in &self.rules {
            let criteria: Vec<_> = rule
                .criteria
                .iter()
                .map(|criterion| with_record_id(criterion.clone(), &self.aliases, snapshot))
                .collect();
            for id in select_by_criteria(snapshot, &criteria, None).unwrap_or_default() {
                overlay(looks.by_component.entry(id).or_default(), &rule.appearance);
            }
        }
        if self.view_overrides {
            for (id, appearance) in view_override_appearances(snapshot) {
                overlay(
                    looks.by_component.entry(id.to_string()).or_default(),
                    appearance,
                );
                if let Some(visible) = appearance.visible {
                    looks.shown_by_view.insert(id.to_string(), visible);
                }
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

/// The look of each of `components` drawn with the Pen Set `pen_set`, its fields, the Umbau-Filter
/// `renovation` and what the Override-Regeln and the View Overrides say of it, `looks`
/// ([`OverrideDisplay::looks`]), by its ID; a component without the field of the Renovation
/// Status is new.
pub(super) fn component_appearances(
    snapshot: &ProjectSnapshot,
    pen_set: Option<&Value>,
    renovation: &RenovationDisplay,
    looks: &Looks,
    components: &[&dyn ComponentSource],
) -> BTreeMap<String, Appearance> {
    // „Umbau“ draws by the Renovation Status (#327).
    let by_status = pen_set.is_some_and(colors_by_renovation_status);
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
            if let Some(look) = looks.of(id) {
                overlay(&mut appearance, look);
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
