/*
 * What the kernel's validation says of the Override-Regeln (#590), in its words. Apart from
 * `OverrideRules.ts`, which reads the components, since `Attributes.ts` checks with it.
 */

import type { ProjectDiagnostic } from "../BackendClient";
import type { MockAttributes } from "./Attributes";

/** The diagnostic of the rule `id` with the text `message` after its name, like the kernel's. */
function diagnostic(
  severity: ProjectDiagnostic["severity"],
  id: string,
  message: string,
): ProjectDiagnostic {
  return {
    severity,
    entityId: id,
    recordPath: "cad/override-rules.json",
    message: `Override Rule ${id} ${message}`,
  };
}

/** The warnings of the rules of `attributes` without a Criteria Set that exists. */
export function overrideRuleWarnings(attributes: MockAttributes): ProjectDiagnostic[] {
  return attributes.overrideRule.flatMap(({ id, values }) => {
    const set = values.criteriaSetRef ?? null;
    if (set === null) {
      return [diagnostic("warning", id, "has no criteriaSetRef, so it hits no component")];
    }
    return attributes.criteriaSet.some((entry) => entry.id === set)
      ? []
      : [
          diagnostic(
            "warning",
            id,
            `criteriaSetRef references missing Criteria Set ${String(set)}, so it hits no component`,
          ),
        ];
  });
}

/** The Validation Errors of the looks of the rules of `attributes`. */
export function overrideRuleErrors(attributes: MockAttributes): ProjectDiagnostic[] {
  return attributes.overrideRule.flatMap(({ id, values }) => {
    const { pen = null, lineTypeRef = null } = values;
    const penNumber =
      typeof pen === "number" && Number.isInteger(pen) && pen >= 1 && pen <= 255;
    const colour = (field: string) => {
      const value = values[field] ?? null;
      return value === null || (typeof value === "string" && /^#[0-9a-f]{6}$/i.test(value))
        ? []
        : [diagnostic("error", id, `${field} must be #rrggbb`)];
    };
    return [
      ...(pen === null || penNumber ? [] : [diagnostic("error", id, "pen must be a pen number")]),
      ...colour("color"),
      ...colour("fill"),
      ...(lineTypeRef === null || attributes.lineType.some((entry) => entry.id === lineTypeRef)
        ? []
        : [
            diagnostic(
              "error",
              id,
              `lineTypeRef references missing Line Type ${String(lineTypeRef)}`,
            ),
          ]),
    ];
  });
}
