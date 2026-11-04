/*
 * The windows and doors of the mock (#331): the parameter list and the presets of the window
 * as the kernel describes them, where an opening sits in its wall (`scene.openings`, the place
 * the mock keeps them), and the kernel's checks of them in its wording: the Validation
 * Warning „Öffnung passt nicht in die Wand“ (`openingDoesNotFit`, #330, ADR 0014), which every
 * change of a wall makes anew, and the Validation Error of two openings of a wall that overlap
 * (`openingsOverlap`). The hole in the wall is the geometry's: the mock's wall keeps its mesh;
 * its plan is cut where the cut plane passes through an opening (`withMockPlan`, #332).
 */

import type {
  ParameterDefinition,
  ParameterValue,
  ProjectDiagnostic,
  SceneOpening,
  SceneWall,
  StoreyScene,
} from "../BackendClient";
import { axisArc, pointBeside, roundCoordinate, wallLength } from "../../plan/WallPlan";
import { MOCK_LAYERS } from "./Attributes";
import type { MockProjectState } from "./MockProject";
import { MOCK_RENOVATION_STATUS, MOCK_RENOVATION_STATUSES } from "./RenovationStatus";

/** The code of the warning „Öffnung passt nicht in die Wand“, as the kernel gives it. */
export const OPENING_DOES_NOT_FIT = "openingDoesNotFit";

/** The code of the Validation Error „Öffnungen überschneiden sich“, as the kernel gives it. */
export const OPENINGS_OVERLAP = "openingsOverlap";

/** The parameter values of a window in the mock, by key of {@link MOCK_WINDOW_PARAMETERS}. */
export type MockWindowParameters = Record<string, ParameterValue | null>;

/** The parameter list of the window, as the kernel describes it, with the mock's Layers. */
export const MOCK_WINDOW_PARAMETERS: ParameterDefinition[] = (() => {
  const parameter = (
    key: string,
    label: string,
    group: ParameterDefinition["group"],
    kind: ParameterDefinition["kind"],
    more: Partial<ParameterDefinition> = {},
  ): ParameterDefinition => ({
    key,
    label,
    group,
    kind,
    attributeKind: null,
    options: [],
    optional: false,
    min: null,
    max: null,
    condition: null,
    columns: [],
    ...more,
  });
  const greaterThanZero = { min: { value: 0, inclusive: false } };
  return [
    parameter("width", "Breite", "dimensions", "length", greaterThanZero),
    parameter("height", "Höhe", "dimensions", "length", greaterThanZero),
    parameter("sillHeight", "Brüstungshöhe", "height", "length"),
    parameter("exteriorSide", "Außenseite", "placement", "choice", {
      options: [
        { value: "left", label: "Links" },
        { value: "right", label: "Rechts" },
      ],
    }),
    parameter("layerRef", "Layer", "display", "cadAttribute", {
      attributeKind: "layer",
      options: MOCK_LAYERS,
    }),
    parameter(MOCK_RENOVATION_STATUS, "Umbau-Status", "general", "choice", {
      options: MOCK_RENOVATION_STATUSES,
    }),
    parameter("description", "Beschreibung", "general", "text", { optional: true }),
  ];
})();

/** The parameters of the Werkzeug-Voreinstellungen of the window: without the description. */
export const MOCK_WINDOW_PRESET_PARAMETERS: ParameterDefinition[] = MOCK_WINDOW_PARAMETERS.filter(
  ({ key }) => key !== "description",
);

/** The standard values of the Werkzeug-Voreinstellungen of the window, as in the core. */
export const MOCK_WINDOW_PRESETS: MockWindowParameters = {
  width: 1,
  height: 1.25,
  sillHeight: 0.9,
  exteriorSide: "left",
  layerRef: MOCK_LAYERS[0].value,
  [MOCK_RENOVATION_STATUS]: "new",
};

/** The openings of `scene`; none where it has none. */
export function openingsOf(scene: StoreyScene): readonly SceneOpening[] {
  return scene.openings ?? [];
}

/**
 * The two ends on the axis of `wall` of an opening `width` wide round `centre` along it, like
 * the kernel (`OpeningParameters::ends`): on a straight axis `width` apart along it; on an arc
 * as far apart in a straight line, the opening flat on their chord. Rounded to 1e-9 m.
 */
export function openingEnds(
  wall: SceneWall,
  centre: number,
  width: number,
): [[number, number], [number, number]] {
  const arc = axisArc(wall);
  const chordHalf = arc === null ? width / 2 : Math.asin(width / 2 / arc.radius) * arc.radius;
  const half = Number.isNaN(chordHalf) ? width / 2 : chordHalf;
  const end = (along: number): [number, number] => {
    const [x, y] = pointBeside(wall, along, 0);
    return [roundCoordinate(x), roundCoordinate(y)];
  };
  return [end(centre - half), end(centre + half)];
}

/** The type of an opening in the kernel's messages, `window` or `door`. */
function typeOf(opening: SceneOpening): string {
  return opening.kind;
}

/**
 * The kernel's warnings „Öffnung passt nicht in die Wand“ of `opening` in `wall`, in its order:
 * beyond the length, then beyond the height.
 */
function fitMessages(opening: SceneOpening, wall: SceneWall): string[] {
  const length = wallLength(wall);
  const name = `${typeOf(opening)} opening ${opening.entityId}`;
  const messages: string[] = [];
  const [from, to] = [
    opening.centerDistance - opening.width / 2,
    opening.centerDistance + opening.width / 2,
  ];
  if (from < 0 || to > length) {
    messages.push(`${name} extends beyond host wall length ${length}`);
  }
  if (opening.bottom < 0 || opening.top > wall.height) {
    messages.push(`${name} extends beyond host wall height ${wall.height}`);
  }
  return messages;
}

/** The record path of `opening`, in the folder of its wall. */
export function openingRecordPath(opening: Pick<SceneOpening, "entityId" | "hostId">): string {
  return `objects/${opening.hostId}/${opening.entityId}.json`;
}

/** Every opening of the project of `state` with its wall, in the order of the scenes. */
function openingsWithWalls(
  state: MockProjectState,
): { opening: SceneOpening; wall: SceneWall }[] {
  return state.project.scenes.flatMap((scene) =>
    openingsOf(scene).flatMap((opening) => {
      const wall = scene.walls.find((candidate) => candidate.entityId === opening.hostId);
      return wall === undefined ? [] : [{ opening, wall }];
    }),
  );
}

/**
 * The kernel's warnings „Öffnung passt nicht in die Wand“ of every opening of `state`, as it
 * validates the project anew after every change.
 */
export function openingWarnings(state: MockProjectState): ProjectDiagnostic[] {
  return openingsWithWalls(state).flatMap(({ opening, wall }) =>
    fitMessages(opening, wall).map(
      (message): ProjectDiagnostic => ({
        severity: "warning",
        entityId: opening.entityId,
        recordPath: openingRecordPath(opening),
        message,
        code: OPENING_DOES_NOT_FIT,
      }),
    ),
  );
}

/**
 * The Validation Errors „Öffnungen überschneiden sich“ that `added`, a new opening of the
 * wall of `openings`, makes with them, like the kernel: two openings overlap where they cover
 * a common area of the wall (along it and above its floor, touching is none); each pair once,
 * at the opening with the larger ID, naming that one first.
 */
export function overlapErrors(
  added: SceneOpening,
  openings: readonly SceneOpening[],
): ProjectDiagnostic[] {
  const overlap = (a: [number, number], b: [number, number]) =>
    a[0] < b[1] - 1e-9 && b[0] < a[1] - 1e-9;
  const along = (opening: SceneOpening): [number, number] => [
    opening.centerDistance - opening.width / 2,
    opening.centerDistance + opening.width / 2,
  ];
  return openings
    .filter(
      (other) =>
        other.hostId === added.hostId &&
        other.entityId !== added.entityId &&
        overlap(along(added), along(other)) &&
        overlap([added.bottom, added.top], [other.bottom, other.top]),
    )
    .map((other) => {
      const [larger, smaller] = added.entityId > other.entityId ? [added, other] : [other, added];
      return {
        severity: "error",
        entityId: larger.entityId,
        recordPath: openingRecordPath(larger),
        message: `${typeOf(larger)} opening ${larger.entityId} overlaps ${typeOf(smaller)} opening ${smaller.entityId}`,
        code: OPENINGS_OVERLAP,
      };
    });
}

/**
 * `scene` of the open project in `state` with each opening where its wall puts it now, like
 * the kernel derives it after every change: its ends from the axis of the wall, and whether it
 * carries the warning „Öffnung passt nicht in die Wand“. An opening without its wall stays as
 * it is.
 */
export function withOpenings(scene: StoreyScene): StoreyScene {
  if (scene.openings === undefined || scene.openings === null) {
    return scene;
  }
  return {
    ...scene,
    openings: scene.openings.map((opening) => {
      const wall = scene.walls.find((candidate) => candidate.entityId === opening.hostId);
      return wall === undefined
        ? opening
        : {
            ...opening,
            ends: openingEnds(wall, opening.centerDistance, opening.width),
            warning: fitMessages(opening, wall).length > 0,
          };
    }),
  };
}
