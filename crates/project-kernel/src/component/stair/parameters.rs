//! „Einstellungen ändern“ of stairs (#603): the settings written into their records through the
//! fields of the stair (`fields.rs`).

use super::Stair;
use super::fields::stair_fields;
use crate::connection::RecordEdits;
use crate::object_parameters::{ParameterSetting, check_condition, component, values_of};
use crate::storey_move::{check_top_storey, new_base_storey, put_on_storey};
use crate::{ChangedRecord, ProjectKernelError, ProjectSnapshot};

/// „Einstellungen ändern“ of the stairs `entity_ids`, whose settings fit the list: their records
/// with the parameters of `settings` set and every other field as it was. A new Base Storey
/// takes the Top Storey along, as „Auf Geschoss verschieben“ does, unless the same change sets
/// it. A setting whose condition does not hold afterwards is an invalid change; the value of a
/// part the stair no longer has stays in its record.
pub(super) fn write_settings(
    snapshot: &ProjectSnapshot,
    entity_ids: &[String],
    settings: &[ParameterSetting],
) -> Result<Vec<ChangedRecord>, ProjectKernelError> {
    let mut edits = RecordEdits::new(snapshot);
    if let Some(storey) = new_base_storey(settings) {
        put_on_storey(snapshot, &mut edits, entity_ids, storey)?;
    }
    let fields = stair_fields();
    for id in entity_ids {
        let (_, list, _) = component(snapshot, id)?;
        let json = edits
            .object_mut(id)
            .expect("a component with a readable record can be edited");
        for setting in fields.in_field_order(settings) {
            // An empty computed value is allowed and has no place in the record.
            if fields
                .definition(&setting.key)
                .is_some_and(|definition| !definition.read_only)
            {
                fields.write(json, setting);
            }
        }
        check_top_storey(snapshot, id, json, settings)?;
        let values = values_of(&Stair, snapshot, &list, json);
        for setting in settings.iter().filter(|setting| setting.value.is_some()) {
            check_condition(&list, &values, id, &setting.key)?;
        }
    }
    let mut records = edits.into_changed_records();
    records.retain(|record| record.before() != record.after());
    Ok(records)
}
