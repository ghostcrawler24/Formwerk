/*
 * The View Overrides of the mock (#591), like `view_override.rs` in the kernel: how one component
 * is drawn in one View, each a record of its own, `views/<view-id>/overrides/<id>.json`, with the
 * prefix and counter `override`. The mock keeps them in the project state, like the Views, so
 * Rückgängig and the branches take them along.
 */

import type {
  ParameterDefinition,
  ParameterSetting,
  ProjectDiagnostic,
  ProjectState,
  ProjectViewOverride,
} from "../BackendClient";
import type { JsonValue } from "../bindings";
import { lookOf, over, type MockAppearance } from "./Appearance";
import { mockAttributeParameters, mockSettingProblem, type MockAttributes } from "./Attributes";
import {
  blockedBy,
  changedTo,
  highestNumber,
  invalid,
  noChange,
  numberedId,
  objectIdsOf,
  type MockChange,
  type MockProjectState,
} from "./MockProject";
import { lookErrors } from "./OverrideRuleChecks";
import { stairsOf, stairStorey } from "./Stairs";
import { blockOf, undrawnAmong } from "./Undrawn";
import { views } from "./Views";

/** The ID prefix of a View Override and its counter. */
export const OVERRIDE_PREFIX = "override";

/** The View Overrides of `project`, by path. */
export function viewOverrides(project: ProjectState): readonly ProjectViewOverride[] {
  return project.viewOverrides ?? [];
}

/** `project` with the View Overrides `overrides`, by path like the kernel. */
export function withViewOverrides<Project extends ProjectState>(
  project: Project,
  overrides: readonly ProjectViewOverride[],
): Project {
  const sorted = [...overrides].sort((left, right) => {
    const [first, second] = [viewOverrideRecordPath(left), viewOverrideRecordPath(right)];
    return first < second ? -1 : first > second ? 1 : 0;
  });
  return { ...project, viewOverrides: sorted };
}

/** Path of the record of a View Override, as the kernel writes it. */
export function viewOverrideRecordPath({
  id,
  viewId,
}: Pick<ProjectViewOverride, "id" | "viewId">): string {
  return `views/${viewId}/overrides/${id}.json`;
}

/** A View Override as the kernel compares its record. */
export function viewOverrideRecord({ viewId, entityId, values }: ProjectViewOverride): JsonValue {
  return {
    references: { viewRef: viewId, ...(entityId === null ? {} : { targetObjectRef: entityId }) },
    parameters: Object.fromEntries(values.map(({ key, value }) => [key, value])) as JsonValue,
  };
}

/** The View Override `id` of its record `record` as {@link viewOverrideRecord} gives it. */
export function viewOverrideOf(id: string, record: JsonValue): ProjectViewOverride {
  const { references = {}, parameters = {} } = record as {
    references?: { viewRef?: string; targetObjectRef?: string };
    parameters?: Record<string, ParameterSetting["value"]>;
  };
  return {
    id,
    viewId: references.viewRef ?? "",
    entityId: references.targetObjectRef ?? null,
    values: inFieldOrder(new Map(Object.entries(parameters))),
  };
}

/** The fields of a View Override: those of an Override-Regel that draw, each optional. */
export function viewOverrideParameters(attributes?: MockAttributes): ParameterDefinition[] {
  return mockAttributeParameters("overrideRule", attributes).filter(
    ({ key }) => key !== "name" && key !== "criteriaSetRef",
  );
}

/** Those of `values` that are set, in the order of {@link viewOverrideParameters}. */
function inFieldOrder(values: ReadonlyMap<string, ParameterSetting["value"]>): ParameterSetting[] {
  return viewOverrideParameters().flatMap(({ key }) => {
    const value = values.get(key) ?? null;
    return value === null ? [] : [{ key, value }];
  });
}

/** The values of `override` by their keys. */
function valuesOf(override: ProjectViewOverride): Record<string, ParameterSetting["value"]> {
  return Object.fromEntries(override.values.map(({ key, value }) => [key, value]));
}

/** The IDs of the components of `state`, those no scene draws included. */
function componentIds(state: MockProjectState): Set<string> {
  return new Set([
    ...objectIdsOf(state),
    ...undrawnAmong(state.components).map(({ id }) => id),
  ]);
}

/** The Storey of each component of `state`; a Subblock is on that of its topmost Block. */
function storeysOf(state: MockProjectState): Map<string, string> {
  const storeys = new Map<string, string>();
  for (const { id } of undrawnAmong(state.components)) {
    const { storeyId } = blockOf(state, id);
    if (storeyId !== null) {
      storeys.set(id, storeyId);
    }
  }
  for (const stair of stairsOf(state)) {
    storeys.set(stair.id, stairStorey(stair));
  }
  for (const scene of state.project.scenes) {
    for (const { entityId } of [
      ...scene.meshes,
      ...scene.walls,
      ...(scene.slabs ?? []),
      ...(scene.openings ?? []),
    ]) {
      storeys.set(entityId, scene.storeyId);
    }
  }
  return storeys;
}

/**
 * „Darstellung in View ändern“ like the core: the components `entityIds` drawn by `settings` in
 * the floor plan View `viewId`. A field without a value goes, the others stay; an override without
 * a field left is removed. What the kernel refuses is an invalid change in its words, a value no
 * drawing can have a Validation Error.
 */
export function setViewOverride(
  viewId: string,
  entityIds: readonly string[],
  settings: readonly ParameterSetting[],
): MockChange {
  return (state, numbers) => {
    const list = viewOverrideParameters(state.attributes);
    for (const setting of settings) {
      if (!list.some(({ key }) => key === setting.key)) {
        return invalid(
          `invalid change: ${setting.key} is no field of a View Override, which changes only ` +
            "how a component is drawn, never its geometry",
        );
      }
      const problem = mockSettingProblem(list, setting, "a View Override");
      if (problem !== null) {
        return invalid(`invalid change: ${problem}`);
      }
    }
    const view = views(state.project).find(({ id }) => id === viewId);
    if (view === undefined) {
      return invalid(`invalid change: ${viewId} is no View`);
    }
    if (view.viewType !== "floorPlan" || view.storeyId === null) {
      return invalid(`invalid change: ${viewId} is no floor plan View`);
    }
    if (entityIds.length === 0) {
      return invalid("invalid change: a View Override needs at least one component");
    }
    const known = componentIds(state);
    const storeys = storeysOf(state);
    const before = viewOverrides(state.project);
    let after = [...before];
    let number = highestNumber(
      before.map(({ id }) => id),
      OVERRIDE_PREFIX,
      numbers.override ?? 0,
    );
    for (const entityId of new Set(entityIds)) {
      if (!known.has(entityId)) {
        return invalid(`invalid change: ${entityId} is no 3D Object of the project`);
      }
      if (storeys.get(entityId) !== view.storeyId) {
        return invalid(
          `invalid change: ${entityId} is not on Storey ${view.storeyId}, which View ${viewId} shows`,
        );
      }
      // After a merge there may be two; the first takes over what they say together.
      const own = before.filter(
        (override) => override.viewId === viewId && override.entityId === entityId,
      );
      const values = new Map<string, ParameterSetting["value"]>();
      for (const override of own) {
        if (override.values.some(({ key }) => key === "pen")) {
          values.delete("color");
        }
        override.values.forEach(({ key, value }) => values.set(key, value));
      }
      settings.forEach(({ key, value }) => values.set(key, value));
      const fields = inFieldOrder(values);
      after = after.filter((override) => !own.includes(override));
      if (fields.length > 0) {
        if (own.length === 0) {
          number += 1;
        }
        const id = own[0]?.id ?? numberedId(OVERRIDE_PREFIX, number);
        after.push({ id, viewId, entityId, values: fields });
      }
    }
    const project = withViewOverrides(state.project, after);
    if (sameOverrides(project, state.project)) {
      return noChange();
    }
    const errors = viewOverrideErrors(project, state.attributes);
    if (errors.length > 0) {
      return blockedBy(errors);
    }
    return changedTo({ ...state, project }, { numbers: { override: number } });
  };
}

/**
 * „Darstellung in View zurücksetzen“ like the core: removes the overrides of the View `viewId`
 * that `ids` name, by their component or by their own ID.
 */
export function resetViewOverrides(viewId: string, ids: readonly string[]): MockChange {
  return (state, numbers) => {
    if (!views(state.project).some(({ id }) => id === viewId)) {
      return invalid(`invalid change: ${viewId} is no View`);
    }
    if (ids.length === 0) {
      return invalid("invalid change: nothing to reset: no ID given");
    }
    const before = viewOverrides(state.project);
    const ofView = before.filter((override) => override.viewId === viewId);
    const known = componentIds(state);
    const unknown = [...new Set(ids)]
      .sort()
      .find(
        (id) =>
          !known.has(id) &&
          !ofView.some((override) => override.id === id || override.entityId === id),
      );
    if (unknown !== undefined) {
      return invalid(
        `invalid change: ${unknown} is neither a component nor a View Override of View ${viewId}`,
      );
    }
    const gone = ofView.filter(
      ({ id, entityId }) => ids.includes(id) || (entityId !== null && ids.includes(entityId)),
    );
    if (gone.length === 0) {
      return noChange();
    }
    return changedTo(
      {
        ...state,
        project: withViewOverrides(
          state.project,
          before.filter((override) => !gone.includes(override)),
        ),
      },
      { numbers: { override: overrideNumber(state, numbers.override) } },
    );
  };
}

/** The highest number of a View Override given out, with those of `state` and `counter`. */
export function overrideNumber(state: MockProjectState, counter: number | undefined): number {
  const ids = viewOverrides(state.project).map(({ id }) => id);
  return highestNumber(ids, OVERRIDE_PREFIX, counter ?? 0);
}

/** Whether both projects have the same View Overrides. */
function sameOverrides(left: ProjectState, right: ProjectState): boolean {
  return JSON.stringify(viewOverrides(left)) === JSON.stringify(viewOverrides(right));
}

/** `project` without those of its View Overrides whose component or View `isGone` says went. */
export function withoutOverrides<Project extends ProjectState>(
  project: Project,
  isGone: (override: ProjectViewOverride) => boolean,
): Project {
  const before = viewOverrides(project);
  const kept = before.filter((override) => !isGone(override));
  return kept.length === before.length ? project : { ...project, viewOverrides: kept };
}

/**
 * How the View Overrides of `state` draw the components in the floor plan of their Storey, by the
 * ID of the component; one of a component on another Storey than its View draws nothing.
 */
export function viewOverrideLooks(state: MockProjectState): ReadonlyMap<string, MockAppearance> {
  const looks = new Map<string, MockAppearance>();
  const all = viewOverrides(state.project);
  if (all.length === 0) {
    return looks;
  }
  const storeys = storeysOf(state);
  for (const override of all) {
    const { entityId, viewId } = override;
    const storeyId = entityId === null ? undefined : storeys.get(entityId);
    if (entityId === null || storeyId === undefined) {
      continue;
    }
    if (views(state.project).find((view) => view.storeyId === storeyId)?.id === viewId) {
      looks.set(entityId, over(looks.get(entityId) ?? {}, lookOf(valuesOf(override))));
    }
  }
  return looks;
}

/** The Validation Errors of the View Overrides of `project` with `attributes`. */
export function viewOverrideErrors(
  project: ProjectState,
  attributes: Pick<MockAttributes, "lineType">,
): ProjectDiagnostic[] {
  return viewOverrides(project).flatMap((override) =>
    lookErrors(valuesOf(override), attributes, (message) => diagnostic("error", override, message)),
  );
}

/** The warnings of the View Overrides of `state` that draw nothing or are a second one. */
export function viewOverrideWarnings(state: MockProjectState): ProjectDiagnostic[] {
  const all = viewOverrides(state.project);
  if (all.length === 0) {
    return [];
  }
  const known = componentIds(state);
  const storeys = storeysOf(state);
  return all.flatMap((override, index) => {
    const { entityId, viewId } = override;
    if (entityId === null) {
      return [
        diagnostic(
          "warning",
          override,
          "names no component in targetObjectRef, so it changes nothing",
        ),
      ];
    }
    const first = all
      .slice(0, index)
      .find((other) => other.viewId === viewId && other.entityId === entityId);
    const shown = views(state.project).find(({ id }) => id === viewId)?.storeyId ?? null;
    const storey = storeys.get(entityId);
    return [
      ...(known.has(entityId)
        ? []
        : [
            {
              ...diagnostic("warning", override, ""),
              entityId: null,
              message:
                `view override ${override.id} is orphaned: related 3D Object ${entityId} is ` +
                "missing",
            },
          ]),
      ...(first === undefined
        ? []
        : [
            {
              ...diagnostic(
                "warning",
                override,
                `is the second one of ${entityId} in View ${viewId} beside ${first.id}; where ` +
                  "both say something, it counts",
              ),
              code: "secondViewOverride",
            },
          ]),
      ...(shown === null || storey === undefined || shown === storey
        ? []
        : [
            {
              ...diagnostic(
                "warning",
                override,
                `changes nothing: ${entityId} is on Storey ${storey}, but View ${viewId} shows ` +
                  `Storey ${shown}`,
              ),
              code: "viewOverrideStorey",
            },
          ]),
    ];
  });
}

/** The diagnostic of `override` with the text `message` after its name, like the kernel's. */
function diagnostic(
  severity: ProjectDiagnostic["severity"],
  override: ProjectViewOverride,
  message: string,
): ProjectDiagnostic {
  return {
    severity,
    entityId: override.id,
    recordPath: viewOverrideRecordPath(override),
    message: `View Override ${override.id} ${message}`,
  };
}
