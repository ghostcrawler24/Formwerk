//! The Override-Regeln (#590): named entries in `cad/override-rules.json` that connect a
//! Criteria Set (`criteriaSetRef`) with a look for the components it hits: `visibility`, `pen`,
//! `color`, `fill` and `lineTypeRef`, each only if the rule has it, e.g. „tragende Wände
//! schwarz“. A rule never changes a component, and a field that is not one of these is a
//! Validation Error. A floor plan draws with several rules in a fixed order; where two say
//! something different of the same component, the later one wins, field by field. A project
//! without the file has no rules; Formwerk supplies none.

use serde::Deserialize;
use serde_json::Value;

use crate::appearance::{COLOR, FILL, PEN, VISIBILITY};
use crate::renovation_filters::LINE_TYPE;
use crate::representation::string_field;
use crate::{Appearance, CadAttribute, CadAttributeKind, Criterion, ProjectSnapshot};

/// The field with the ID of the Criteria Set whose components the rule draws. Missing, or
/// naming a set the project does not have, the rule hits nothing (a Validation Warning).
pub(crate) const CRITERIA_SET: &str = "criteriaSetRef";

/// Every field an entry may have.
pub(crate) const FIELDS: [&str; 9] = [
    "id",
    "branchId",
    "name",
    CRITERIA_SET,
    VISIBILITY,
    PEN,
    COLOR,
    FILL,
    LINE_TYPE,
];

/// An Override-Regel ready to draw with: the criteria of its Criteria Set and the look of what
/// they hit.
#[derive(Debug, Clone, PartialEq)]
pub struct OverrideRule {
    pub criteria: Vec<Criterion>,
    pub appearance: Appearance,
}

/// The entries of `snapshot` that `chosen` names, in the order of `chosen`; an ID the project
/// does not have (any more) is passed over.
pub fn chosen_override_rules<'s>(
    snapshot: &'s ProjectSnapshot,
    chosen: &[String],
) -> Vec<&'s CadAttribute> {
    chosen
        .iter()
        .filter_map(|id| snapshot.cad_attribute_of(CadAttributeKind::OverrideRule, id))
        .collect()
}

/// The rules [`chosen_override_rules`] gives, ready to draw with, in their order; without those
/// whose Criteria Set is missing or unreadable, which hit nothing.
pub fn override_rules(snapshot: &ProjectSnapshot, chosen: &[String]) -> Vec<OverrideRule> {
    chosen_override_rules(snapshot, chosen)
        .into_iter()
        .filter_map(|rule| override_rule_of(snapshot, rule.json()))
        .collect()
}

/// The rule with the fields of `rule`, an entry or a rule of a Saved View's own (#594), ready to
/// draw with; `None` if its Criteria Set is missing or unreadable, so that it hits nothing.
pub(crate) fn override_rule_of(snapshot: &ProjectSnapshot, rule: &Value) -> Option<OverrideRule> {
    let set = string_field(rule, CRITERIA_SET)?;
    let set = snapshot.cad_attribute_of(CadAttributeKind::CriteriaSet, set)?;
    Some(OverrideRule {
        criteria: Vec::deserialize(set.json().get("criteria")?).ok()?,
        appearance: Appearance::of_override(rule),
    })
}
