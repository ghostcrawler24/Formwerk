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
  type MockProjectState,
} from "../MockProject";
import {
  isSlab,
  slabLayers,
  slabParameters,
  slabReferenceError,
  slabReferenceErrors,
  withSlabValues,
  type MockSlabParameters,
} from "../SlabParameters";
import { savedViews } from "../SavedViews";
import { slopeErrors } from "../SlabSlopes";
import {
  attributeUsages,
  referenceLineError,
  wallAssemblyErrors,
  wallParameters,
  type MockWallParameters,
} from "../WallParameters";
import { viewOverrideErrors, viewOverrides } from "../ViewOverrides";
import { withWallValues } from "./ChangeParameters";

/**
 * „Attribute ändern“ (#174): the edits in their order on the mock's CAD Attributes; a new
 * entry gets the next ID of its kind, never given out again. Like the kernel, deleting an
 * entry a wall uses is blocked with its text, and an unknown ID or key and a value of the wrong
 * kind are an error. Walls and slabs with an Assembly the edits change follow its layers;
 * otherwise the scenes stay as they are.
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
      renovationFilter: [...before.renovationFilter],
      modelViewOptions: [...before.modelViewOptions],
      overrideRule: [...before.overrideRule],
    };
    const counters = new Map(numbers.attributes);
    const kindOf = (id: string) =>
      MOCK_ATTRIBUTE_KINDS.find(({ kind }) => before[kind].some((entry) => entry.id === id));
    // Like the kernel, each setting in its order: its key and the kind of its value.
    const settingProblem = (kind: CadAttributeKind, settings: ParameterSetting[]) => {
      const list = mockKindParameters(kind, before);
      const label = MOCK_ATTRIBUTE_KINDS.find((entry) => entry.kind === kind)?.label ?? kind;
      const owner = `${kind === "assembly" || kind === "overrideRule" ? "an" : "a"} ${label}`;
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
    // The slabs, the Override-Regeln (#590) and the View Overrides (#591) have errors of their
    // own, see below; a Saved View whose combination goes only warns (#583).
    const isOverride = (id: string) =>
      before.overrideRule.some((rule) => rule.id === id) ||
      viewOverrides(state.project).some((override) => override.id === id);
    const isSavedView = (id: string) => savedViews(state.project).some((view) => view.id === id);
    const errors: ProjectDiagnostic[] = deleted.flatMap((id) =>
      (usages.get(id) ?? []).filter((entityId) => !isSlab(state, entityId) && !isOverride(entityId) && !isSavedView(entityId)).map((entityId) => ({
        severity: "error" as const,
        entityId,
        recordPath: `objects/${entityId}/object.json`,
        message: `3D Object ${entityId} layerRef references missing Layer ${id}`,
      })),
    );
    errors.push(...mockAttributeErrors(after));
    errors.push(...typeErrors(after));
    errors.push(...viewOverrideErrors(state.project, after));
    errors.push(...wallAssemblyErrors(state, after));
    errors.push(...slabReferenceErrors(state, after));
    const layered = withChangedAssemblies({ ...state, attributes: after }, before);
    errors.push(...layered.errors);
    if (errors.length > 0) {
      return blockedBy(errors);
    }
    // Deleting a used Window or Door Type gives its windows and doors its values, in the same
    // change (#346).
    const parameters = withoutDeletedTypes(state, deleted);
    return changedTo(
      { ...state, project: layered.project, attributes: after, parameters },
      { numbers: { attributes: counters } },
    );
  };
}

/**
 * The open project in `state`, whose CAD Attributes were `before`, with the walls and slabs of
 * the Assemblies with other layers than before as thick as these now, their reference lines in
 * place, like the kernel derives them; and its Validation Errors of those whose reference line
 * or slope arrow is on a layer their Assembly no longer has.
 */
function withChangedAssemblies(
  state: MockProjectState,
  before: MockProjectState["attributes"],
): { project: MockProjectState["project"]; errors: ProjectDiagnostic[] } {
  const layersOf = (attributes: MockProjectState["attributes"], id: string) =>
    JSON.stringify(attributes.assembly.find((entry) => entry.id === id)?.values.layers);
  const changed = new Set<unknown>(
    state.attributes.assembly
      .filter(({ id }) => layersOf(before, id) !== layersOf(state.attributes, id))
      .map(({ id }) => id),
  );
  const slabs = new Map<string, MockSlabParameters>();
  const walls = new Map<string, MockWallParameters>();
  const errors: ProjectDiagnostic[] = [];
  const error = (entityId: string, message: string | null) => {
    if (message !== null) {
      const recordPath = `objects/${entityId}/object.json`;
      errors.push({ severity: "error", entityId, recordPath, message });
    }
  };
  for (const slab of state.project.scenes.flatMap((scene) => scene.slabs ?? [])) {
    const values = slabParameters(state, slab.entityId);
    if (values?.structure === "assembly" && changed.has(values.assemblyRef)) {
      slabs.set(slab.entityId, values);
      error(slab.entityId, slabReferenceError(slab.entityId, values, state.attributes));
      errors.push(...slopeErrors(slab, slabLayers(values, state.attributes).length));
    }
  }
  for (const { entityId } of state.project.scenes.flatMap((scene) => scene.walls)) {
    const values = wallParameters(state, entityId);
    if (values?.structure === "assembly" && changed.has(values.assemblyRef)) {
      walls.set(entityId, values);
      error(entityId, referenceLineError(entityId, values, state.attributes));
    }
  }
  const project = withWallValues(state, [...walls.keys()], walls, false);
  return { project: withSlabValues({ ...state, project }, [...slabs.keys()], slabs), errors };
}
