import type {
  CadAttributeEdit,
  CadAttributeKind,
  ParameterSetting,
  ProjectDiagnostic,
} from "../../BackendClient";
import {
  MOCK_ATTRIBUTE_KINDS,
  mockAttributeErrors,
  mockAttributeParameters,
  withoutRowPositions,
  type MockAttributeEntry,
} from "../Attributes";
import {
  blockedBy,
  changedTo,
  highestNumber,
  invalid,
  numberedId,
  type MockChange,
} from "../MockProject";
import { attributeUsages, wallAssemblyErrors } from "../WallParameters";

/**
 * „Attribute ändern“ (#174): the edits in their order on the mock's CAD Attributes; a new
 * entry gets the next ID of its kind, never given out again. Like the kernel, deleting an
 * entry a wall uses is blocked with its text, and an unknown ID or key is an error. The
 * scenes stay as they are.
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
    };
    const counters = new Map(numbers.attributes);
    const kindOf = (id: string) =>
      MOCK_ATTRIBUTE_KINDS.find(({ kind }) => before[kind].some((entry) => entry.id === id));
    const unknownKey = (kind: CadAttributeKind, settings: ParameterSetting[]) => {
      const keys = mockAttributeParameters(kind).map(({ key }) => key);
      const label = MOCK_ATTRIBUTE_KINDS.find((entry) => entry.kind === kind)?.label ?? kind;
      const unknown = settings.find(({ key }) => !keys.includes(key));
      return unknown === undefined
        ? null
        : `invalid change: ${unknown.key} is no parameter of a ${label}`;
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
        const unknown = unknownKey(edit.kind, edit.settings);
        if (unknown !== null) {
          return invalid(unknown);
        }
        const prefix = MOCK_ATTRIBUTE_KINDS.find(({ kind }) => kind === edit.kind)?.prefix ?? "";
        const ids = Object.values(after).flatMap((entries) => entries.map((entry) => entry.id));
        const number = highestNumber(ids, prefix, counters.get(prefix) ?? 0) + 1;
        counters.set(prefix, number);
        after[edit.kind].push({
          id: numberedId(prefix, number),
          values: withSettings({}, edit.settings),
        });
        continue;
      }
      const found = kindOf(edit.id);
      if (found === undefined) {
        return invalid(`invalid change: ${edit.id} is no CAD Attribute of the project`);
      }
      if (edit.action === "change") {
        const unknown = unknownKey(found.kind, edit.settings);
        if (unknown !== null) {
          return invalid(unknown);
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
      (usages.get(id) ?? []).map((wallId) => ({
        severity: "error" as const,
        entityId: wallId,
        recordPath: `objects/${wallId}/object.json`,
        message: `3D Object ${wallId} layerRef references missing Layer ${id}`,
      })),
    );
    errors.push(...mockAttributeErrors(after));
    errors.push(...wallAssemblyErrors(state, after));
    if (errors.length > 0) {
      return blockedBy(errors);
    }
    return changedTo({ ...state, attributes: after }, { numbers: { attributes: counters } });
  };
}
