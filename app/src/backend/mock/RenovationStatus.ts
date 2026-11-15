/*
 * The Renovation Status (Umbau-Status, #319) of a component in the mock: the key, the three
 * statuses and the kernel's check of a setting, in its wording.
 */

import type { ParameterSetting } from "../BackendClient";

/** The key of the Renovation Status of a component (#319), a field in the frame of its record. */
export const MOCK_RENOVATION_STATUS = "renovationStatus";

/** The Renovation Statuses with their labels, in the order of the dialog, as in the kernel. */
export const MOCK_RENOVATION_STATUSES = [
  { value: "existing", label: "Bestand" },
  { value: "demolish", label: "Abbruch" },
  { value: "new", label: "Neu" },
];

/**
 * The kernel's check of a setting of the Renovation Status (#319): one of the three, in its
 * wording; `null` if it fits.
 */
export function renovationStatusError(setting: ParameterSetting): string | null {
  const { value } = setting;
  if (value === null) {
    return `invalid change: ${MOCK_RENOVATION_STATUS} cannot be empty`;
  }
  if (typeof value !== "string") {
    return `invalid change: ${MOCK_RENOVATION_STATUS} takes a text`;
  }
  return MOCK_RENOVATION_STATUSES.some((status) => status.value === value)
    ? null
    : `invalid change: ${MOCK_RENOVATION_STATUS} takes one of ${MOCK_RENOVATION_STATUSES.map((status) => status.value).join(", ")}`;
}
