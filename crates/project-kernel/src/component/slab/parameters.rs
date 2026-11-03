//! „Decke anlegen“ of slabs: the settings of a new slab written into its record through the
//! fields of the slab (`fields.rs`). „Einstellungen ändern“ of slabs follows with #305.

use serde_json::Value;

use super::Slab;
use super::fields::{slab_fields, write};
use crate::object_parameters::{ParameterSetting, check_condition, values_of};
use crate::{ProjectKernelError, ProjectSnapshot};

/// „Decke anlegen“: writes `settings` into `json`, the record of the new slab `id`, in their
/// order. Each setting must be one of the slab's list with a value of its kind and apply
/// with the values written, otherwise it is an invalid change.
pub(crate) fn write_new_slab(
    snapshot: &ProjectSnapshot,
    json: &mut Value,
    id: &str,
    settings: &[ParameterSetting],
) -> Result<(), ProjectKernelError> {
    let fields = slab_fields();
    for setting in settings {
        fields.check(setting)?;
    }
    for setting in settings {
        write(json, setting);
    }
    let list = fields.parameter_list();
    let values = values_of(&Slab, snapshot, &list, json);
    for setting in settings {
        check_condition(&list, &values, id, &setting.key)?;
    }
    Ok(())
}
