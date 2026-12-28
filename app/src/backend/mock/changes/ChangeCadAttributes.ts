import type {
  CadAttributeEdit,
  CadAttributeKind,
  ParameterSetting,
  ProjectDiagnostic,
} from "../../BackendClient";
import {
  MOCK_ATTRIBUTE_KINDS,
  mockAttributeErrors,
  mockSettingProblem,
  withoutRowPositions,
  type MockAttributeEntry,
} from "../Attributes";
import {
  isTypeKind,
  mockKindParameters,
  nextTypeCode,
  typeErrors,
  withoutDeletedTypes,
} from "../OpeningTypes";
import {
  blockedBy,
  changedTo,
  highestNumber,
  invalid,
  numberedId,
  type MockChange,
} from "../MockProject";
import { isSlab, slabReferenceErrors } from "../SlabParameters";
import { attributeUsages, wallAssemblyErrors } from "../WallParameters";

/**
 * „Attribute ändern“ (#174): the edits in their order on the mock's CAD Attributes; a new
 * entry gets the next ID of its kind, never given out again. Like the kernel, deleting an
 * entry a wall uses is blocked with its text, and an unknown ID or key and a value of the wrong
 * kind are an error. The scenes stay as they are.
 */
export function changeCadAttributes(edits: CadAttributeEdit[]): MockChange {
  return (state, numbers) => {
    const before = state.attributes;
    const after: Record<CadAttributeKind, MockAttributeEntry[]> = {
      layer: [...before.layer],
      penSet: [...before.penSet],
      hatchPattern: [...before.hatchPattern],
      surface: [...before.surface],
      buildingMaterial: [...before.buildingMaterial],
      assembly: [...before.assembly],
      lineType: [...before.lineType],
      criteriaSet: [...before.criteriaSet],
      layerCombination: [...before.layerCombination],
      windowType: [...before.windowType],
      doorType: [...before.doorType],
    };
    const counters = new Map(numbers.attributes);
    const kindOf = (id: string) =>
      MOCK_ATTRIBUTE_KINDS.find(({ kind }) => before[kind].some((entry) => entry.id === id));
    // Like the kernel, each setting in its order: its key and the kind of its value.
    const settingProblem = (kind: CadAttributeKind, settings: ParameterSetting[]) => {
      const list = mockKindParameters(kind, before);
      const label = MOCK_ATTRIBUTE_KINDS.find((entry) => entry.kind === kind)?.label ?? kind;
      const owner = `${kind === "assembly" ? "an" : "a"} ${label}`;
      for (const setting of settings) {
        const problem = mockSettingProblem(list, setting, owner);
        if (problem !== null) {
          return `invalid change: ${problem}`;
        }
      }
      return null;
    };
    const withSettings = (
      values: MockAttributeEntry["values"],
      settings: ParameterSetting[],
    ): MockAttributeEntry["values"] => ({
      ...values,
      ...Object.fromEntries(settings.map(({ key, value }) => [key, withoutRowPositions(value)])),
    });
    const deleted: string[] = [];
    for (const edit of edits) {
      if (edit.action === "create") {
        const problem = settingProblem(edit.kind, edit.settings);
        if (problem !== null) {
          return invalid(problem);
        }
        const prefix = MOCK_ATTRIBUTE_KINDS.find(({ kind }) => kind === edit.kind)?.prefix ?? "";
        const ids = Object.values(after).flatMap((entries) => entries.map((entry) => entry.id));
        const number = highestNumber(ids, prefix, counters.get(prefix) ?? 0) + 1;
        counters.set(prefix, number);
        // A Window or Door Type without a code gets the next free one (#344).
        const kind = edit.kind;
        const code: MockAttributeEntry["values"] =
          isTypeKind(kind) && !edit.settings.some(({ key }) => key === "code")
            ? { code: nextTypeCode(kind, after[kind]) }
            : {};
        after[edit.kind].push({
          id: numberedId(prefix, number),
          values: withSettings(code, edit.settings),
        });
        continue;
      }
      const found = kindOf(edit.id);
      if (found === undefined) {
        return invalid(`invalid change: ${edit.id} is no CAD Attribute of the project`);
      }
      if (edit.action === "change") {
        const problem = settingProblem(found.kind, edit.settings);
        if (problem !== null) {
          return invalid(problem);
        }
        after[found.kind] = after[found.kind].map((entry) =>
          entry.id === edit.id
            ? { id: entry.id, values: withSettings(entry.values, edit.settings) }
            : entry,
        );
      } else {
        after[found.kind] = after[found.kind].filter((entry) => entry.id !== edit.id);
        deleted.push(edit.id);
      }
    }

    const usages = attributeUsages(state);
    const errors: ProjectDiagnostic[] = deleted.flatMap((id) =>
      (usages.get(id) ?? []).filter((wallId) => !isSlab(state, wallId)).map((wallId) => ({
        severity: "error" as const,
        entityId: wallId,
        recordPath: `objects/${wallId}/object.json`,
        message: `3D Object ${wallId} layerRef references missing Layer ${id}`,
      })),
    );
    errors.push(...mockAttributeErrors(after));
    errors.push(...typeErrors(after));
    errors.push(...wallAssemblyErrors(state, after));
    errors.push(...slabReferenceErrors(state, after));
    if (errors.length > 0) {
      return blockedBy(errors);
    }
    // Deleting a used Window or Door Type gives its windows and doors its values, in the same
    // change (#346).
    const parameters = withoutDeletedTypes(state, deleted);
    return changedTo(
      { ...state, attributes: after, parameters },
      { numbers: { attributes: counters } },
    );
  };
}
