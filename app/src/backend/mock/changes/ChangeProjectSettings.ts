import type {
  ParameterSetting,
  ParameterValue,
  ProjectDiagnostic,
  ProjectState,
} from "../../BackendClient";
import { blockedBy, changedTo, invalid, type MockChange } from "../MockProject";
import { MOCK_PROJECT_SETTINGS_PARAMETERS } from "../ProjectSettings";

/**
 * „Projekt-Einstellungen ändern“: name and units go into the project state, the rest into
 * the mock's project info. Like the kernel, decimals that are no whole number from 0 to 6 and
 * a minimum slope below 0 (#314) are blocked, and an unknown key or an empty name is an error.
 */
export function changeProjectSettings(settings: ParameterSetting[]): MockChange {
  return (state) => {
    const { project } = state;
    for (const setting of settings) {
      if (!MOCK_PROJECT_SETTINGS_PARAMETERS.some(({ key }) => key === setting.key)) {
        return invalid(`invalid change: ${setting.key} is no parameter of the Project Settings`);
      }
      if (setting.key === "name" && setting.value === null) {
        return invalid("invalid change: name cannot be empty");
      }
    }
    const wholeFromZeroToSix = (value: ParameterValue | null) =>
      typeof value === "number" && Number.isInteger(value) && value >= 0 && value <= 6;
    // The minimum slope of a flat roof (#314), in per cent.
    const atLeastZero = (value: ParameterValue | null) =>
      typeof value === "number" && Number.isFinite(value) && value >= 0;
    const errors: ProjectDiagnostic[] = settings.flatMap(({ key, value }) =>
      key.endsWith("Decimals") && !wholeFromZeroToSix(value)
        ? [settingsError(`settings.${key} must be a whole number from 0 to 6`)]
        : key === "minimumSlope" && !atLeastZero(value)
          ? [settingsError("settings.minimumSlope must be a number of at least 0")]
          : key === "minimumDoorClearWidth" && !atLeastZero(value)
            ? [settingsError("settings.minimumDoorClearWidth must be a number of at least 0")]
            : key === "pocketClearance" && !atLeastZero(value)
              ? [settingsError("settings.pocketClearance must be a number of at least 0")]
              : [],
    );
    if (errors.length > 0) {
      return blockedBy(errors);
    }

    const after: Record<string, ParameterValue | null> = { ...state.projectInfo };
    let changed: ProjectState = { ...project, units: { ...project.units } };
    for (const { key, value } of settings) {
      if (key === "name") {
        changed = { ...changed, name: String(value) };
      } else if (key.startsWith("units.")) {
        changed = { ...changed, units: { ...changed.units, [key.slice("units.".length)]: value } };
      } else {
        after[key] = value;
      }
    }
    return changedTo({ ...state, project: changed, projectInfo: after });
  };
}

/** The kernel's Validation Error `message` of `project.json`. */
function settingsError(message: string): ProjectDiagnostic {
  return { severity: "error", entityId: null, recordPath: "project.json", message };
}
