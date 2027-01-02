import type {
  ProjectDiagnostic,
  ProjectState,
  ProjectStorey,
  StoreyEntry,
} from "../../BackendClient";
import { PLANE_TOLERANCE } from "../../../plan/Plane";
import { roundCoordinate } from "../../../plan/WallPlan";
import {
  blockedBy,
  changedTo,
  highestNumber,
  invalid,
  noChange,
  numberedId,
  type MockChange,
  type MockProjectState,
} from "../MockProject";
import { openingsOf } from "../Openings";
import { MOCK_EMPTY_PLAN } from "../Scene";
import { savedViewsAfter } from "../SavedViews";
import { slabsOf } from "../Slabs";
import { stairErrors } from "../Stairs";
import { objectRecordPath, undrawnAmong } from "../Undrawn";
import { overrideNumber, withoutOverrides } from "../ViewOverrides";
import { floorPlanView, VIEW_PREFIX, views, viewsAfter } from "../Views";

/**
 * „Geschosse ändern“ like the kernel: the Storeys become `storeys`, new ones with new IDs in
 * the order of the list, never given out twice, sorted by elevation; the meshes of a Storey
 * that moves go along in z, its windows and doors stay in their walls; a stair (#604) reaches as
 * high as its Storeys lie then. Its floor plan View comes, goes and is renamed with a Storey
 * (#577, {@link viewsAfter}). The rules for Storeys
 * are blocked with the kernel's texts, an unknown ID is its error, and the same Storeys again
 * are no Undo Step.
 */
export function changeStoreys(storeys: StoreyEntry[]): MockChange {
  return (state, numbers) => {
    const { project } = state;
    const unknown = storeys.find(
      (entry) => entry.id !== null && !project.storeys.some((storey) => storey.id === entry.id),
    );
    if (unknown !== undefined) {
      return invalid(`invalid change: there is no Storey ${unknown.id}`);
    }
    // New IDs in the order of the list, like the kernel never given out twice.
    let storeyNumber = highestNumber(
      project.storeys.map((storey) => storey.id),
      "storey",
      numbers.storey,
    );
    const created: ProjectStorey[] = [];
    const changedStoreys = storeys
      .map((entry): ProjectStorey => {
        const { name, elevation, height } = entry;
        if (entry.id !== null) {
          return { id: entry.id, name, elevation, height };
        }
        storeyNumber += 1;
        const storey = { id: numberedId("storey", storeyNumber), name, elevation, height };
        created.push(storey);
        return storey;
      })
      .sort((lower, upper) => lower.elevation - upper.elevation);

    const errors = [
      ...storeyErrors(changedStoreys),
      // Like the kernel in the order of the files, each named by its Block.
      ...[
        ...missingStoreyErrors(state, changedStoreys),
        ...stairErrors({ ...state, project: { ...project, storeys: changedStoreys } }),
      ].sort((left, right) => (left.entityId ?? "").localeCompare(right.entityId ?? "")),
    ];
    if (errors.length > 0) {
      return blockedBy(errors);
    }
    const unchanged =
      changedStoreys.length === project.storeys.length &&
      changedStoreys.every((storey, index) => {
        const before = project.storeys[index];
        return (
          storey.id === before.id &&
          storey.name === before.name &&
          storey.elevation === before.elevation &&
          storey.height === before.height
        );
      });
    if (unchanged) {
      // Like the core: a change that changes no file is no Undo Step.
      return noChange();
    }

    let viewNumber = highestNumber(
      views(project).map((view) => view.id),
      VIEW_PREFIX,
      numbers.view ?? 0,
    );
    const newViews = created.map((storey) => {
      viewNumber += 1;
      return floorPlanView(numberedId(VIEW_PREFIX, viewNumber), storey);
    });
    const changedViews = viewsAfter(project, changedStoreys, newViews);
    // A View that goes takes its View Overrides along (#591).
    const goneViews = new Set(
      views(project)
        .map(({ id }) => id)
        .filter((id) => !changedViews.some((view) => view.id === id)),
    );
    const changed: ProjectState = {
      ...withoutOverrides(project, ({ viewId }) => goneViews.has(viewId)),
      storeys: changedStoreys,
      views: changedViews,
      // The Saved Views of a deleted Storey's View go along (#578).
      ...(project.savedViews === undefined
        ? {}
        : { savedViews: savedViewsAfter(project, changedStoreys) }),
      // The walls of a Storey follow its new elevation.
      scenes: changedStoreys.map((storey) => {
        const before = project.storeys.find((other) => other.id === storey.id);
        const scene = project.scenes.find((other) => other.storeyId === storey.id);
        const offset = before === undefined ? 0 : storey.elevation - before.elevation;
        return {
          storeyId: storey.id,
          walls: scene?.walls ?? [],
          surfaces: scene?.surfaces ?? [],
          ...(scene?.slabs == null
            ? {}
            : {
                slabs: scene.slabs!.map((slab) => ({
                  ...slab,
                  top: roundCoordinate(slab.top + offset),
                })),
              }),
          // Along their wall and above its floor, so they move with it.
          ...(scene?.openings == null ? {} : { openings: scene.openings }),
          ...MOCK_EMPTY_PLAN,
          meshes: (scene?.meshes ?? []).map((mesh) => ({
            ...mesh,
            positions: mesh.positions.map((value, index) =>
              index % 3 === 2 ? value + offset : value,
            ),
          })),
        };
      }),
    };
    return changedTo({ ...state, project: changed }, {
      numbers: {
        storey: storeyNumber,
        view: viewNumber,
        override: overrideNumber(state, numbers.override),
      },
    });
  };
}

/**
 * The Validation Errors the kernel gives the Blocks of `state` that stand on a Storey not among
 * `storeys`, each naming its Block, but for the stairs, which say more (see {@link stairErrors});
 * what sits in a Block has no Storey of its own.
 */
function missingStoreyErrors(
  state: MockProjectState,
  storeys: readonly ProjectStorey[],
): ProjectDiagnostic[] {
  const onStoreys = [
    ...state.project.scenes.flatMap((scene) => {
      const hosted = openingsOf(scene).map(({ entityId }) => entityId);
      const drawn = [...scene.meshes, ...scene.walls, ...slabsOf(scene)];
      return [...new Set(drawn.map(({ entityId }) => entityId))]
        .filter((id) => !hosted.includes(id))
        .map((id) => ({ id, storeyId: scene.storeyId }));
    }),
    ...undrawnAmong(state.components).filter(({ hostId }) => hostId == null),
  ];
  return onStoreys
    .filter(({ storeyId }) => storeyId != null && !storeys.some(({ id }) => id === storeyId))
    .map(({ id, storeyId }) => ({
      severity: "error",
      entityId: id,
      recordPath: objectRecordPath(state, id),
      message: `baseStorey references missing Storey ${storeyId}`,
    }));
}

/**
 * The Validation Errors the kernel gives the Storeys `storeys` (ascending) by the rules for
 * Storeys, in its order and wording, each naming its Storey.
 */
function storeyErrors(storeys: readonly ProjectStorey[]): ProjectDiagnostic[] {
  const errors: ProjectDiagnostic[] = [];
  const report = (entityId: string | null, message: string) =>
    errors.push({ severity: "error", entityId, recordPath: "storeys.json", message });
  if (storeys.length === 0) {
    report(null, "storeys.json must contain at least one Storey");
  }
  let preceding: ProjectStorey | undefined;
  for (const storey of storeys) {
    if (storey.name.trim() === "") {
      report(storey.id, `Storey ${storey.id} must have a name that is not blank`);
    }
    if (!Number.isFinite(storey.elevation)) {
      report(storey.id, `Storey ${storey.id} elevation must be a finite number`);
      continue;
    }
    if (preceding !== undefined && storey.elevation <= preceding.elevation) {
      report(
        storey.id,
        `Storey ${storey.id} elevation ${storey.elevation} must be greater than elevation ${preceding.elevation} of the preceding Storey ${preceding.id}`,
      );
    }
    preceding = storey;
  }
  storeys.forEach((storey, index) => {
    if (!Number.isFinite(storey.height) || storey.height <= 0) {
      report(storey.id, `Storey ${storey.id} height must be a finite number greater than 0`);
      return;
    }
    const next = storeys[index + 1];
    const distance = next === undefined ? null : next.elevation - storey.elevation;
    if (
      distance !== null &&
      distance > 0 &&
      Math.abs(storey.height - distance) > PLANE_TOLERANCE
    ) {
      report(
        storey.id,
        `Storey ${storey.id} height ${storey.height} must equal the distance ${roundCoordinate(distance)} to the next Storey ${next.id}`,
      );
    }
  });
  return errors;
}
