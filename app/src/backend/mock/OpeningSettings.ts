/*
 * The settings of the windows in the mock (#332): the values of a window (from its place in the
 * scene and what the changes gave it), „Einstellungen ändern“ and „Spritze“ of windows like the
 * kernel, the windows on the Layers of a kind (hidden, locked), and the area of an opening in
 * the floor plan, which a click hits.
 */

import type {
  ParameterSetting,
  ParameterValue,
  ProjectDiagnostic,
  SceneOpening,
  SceneWall,
  StoreyScene,
} from "../BackendClient";
import { facesAcrossAxis, roundCoordinate, wallLength } from "../../plan/WallPlan";
import type { MockAttributeEntry } from "./Attributes";
import { conditionError } from "./Conditions";
import { blockedBy, changedTo, invalid, noChange, type MockChange, type MockProjectState } from "./MockProject";
import { sceneCorner } from "./Corner";
import {
  MOCK_WINDOW_PARAMETERS,
  MOCK_WINDOW_PRESET_PARAMETERS,
  MOCK_WINDOW_PRESETS,
  cornerErrors,
  openingRecordPath,
  openingsOf,
  overlapErrors,
  windowBoundErrors,
  inFieldOrder,
  windowValues,
  withWindowValue,
  type MockWindowParameters,
} from "./Openings";
import {
  partMaterialErrors,
  typeKeys,
  typeKindOf,
  typeRefError,
  typeValues,
  TYPE_REF,
} from "./OpeningTypes";
import { findPart, hasDetail, lostPart, partStays } from "./PartDetails";
import { MOCK_RENOVATION_STATUS, renovationStatusError } from "./RenovationStatus";
import { revealErrors, revealValues, sceneReveal } from "./Reveal";
import { objectRecordPath, undrawnAmong } from "./Undrawn";
import { sceneShape } from "./WindowShape";
import { referenceAboveFloor } from "./SlabBelow";
import {
  doorBoundErrors,
  doorValues,
  inDoorFieldOrder,
  MOCK_DOOR_PARAMETERS,
  MOCK_DOOR_PRESET_PARAMETERS,
  MOCK_DOOR_PRESETS,
  NARROW_DOOR,
  SLIDE_BEYOND_WALL,
  slideTravel,
  slidingKind,
  withDoorValue,
} from "./Doors";
import { MOCK_MINIMUM_DOOR_CLEAR_WIDTH } from "./ProjectSettings";

/** The opening `entityId` of the project of `state` and the scene that has it, or `null`. */
export function findOpening(
  state: MockProjectState,
  entityId: string,
): { opening: SceneOpening; scene: StoreyScene } | null {
  for (const scene of state.project.scenes) {
    const opening = openingsOf(scene).find((candidate) => candidate.entityId === entityId);
    if (opening !== undefined) {
      return { opening, scene };
    }
  }
  return null;
}

/** Whether the mock has the window or door `entityId`. */
export function isOpening(state: MockProjectState, entityId: string): boolean {
  return findOpening(state, entityId) !== null;
}

/** Whether the mock has the door `entityId` (#335). */
export function isDoor(state: MockProjectState, entityId: string): boolean {
  return findOpening(state, entityId)?.opening.kind === "door";
}

/**
 * What „Einstellungen ändern“ and „Spritze“ go by for an opening of the kind `kind`: its
 * parameter list and presets, how the core reads and writes its values and checks their
 * bounds; of a window (#332, #333) or of a door (#335).
 */
function rulesOf(kind: SceneOpening["kind"]) {
  return kind === "door"
    ? {
        parameters: MOCK_DOOR_PARAMETERS,
        presetParameters: MOCK_DOOR_PRESET_PARAMETERS,
        presets: MOCK_DOOR_PRESETS,
        read: doorValues,
        write: withDoorValue,
        boundErrors: doorBoundErrors,
      }
    : {
        parameters: MOCK_WINDOW_PARAMETERS,
        presetParameters: MOCK_WINDOW_PRESET_PARAMETERS,
        presets: MOCK_WINDOW_PRESETS,
        read: windowValues,
        write: withWindowValue,
        boundErrors: windowBoundErrors,
      };
}

/**
 * The values of the window `entityId`: its rough opening, sill height and exterior side from
 * its place in the scene, the rest from what the changes gave it, else the standard ones. Of a
 * door (#335) its rough opening, threshold height and sides likewise.
 */
export function openingParameters(
  state: MockProjectState,
  entityId: string,
): MockWindowParameters | null {
  const found = findOpening(state, entityId);
  if (found === null) {
    return null;
  }
  const { opening, scene } = found;
  // The value of the opening before the value of its type before the standard value (#344).
  const own = state.parameters.get(entityId);
  const given = { ...typeValues(state.attributes, opening.kind, own?.typeRef), ...own };
  // The height is stored from its reference, the scene has it above the floor (#348).
  const wall = scene.walls.find(({ entityId: id }) => id === opening.hostId);
  const reference = (heightReference: ParameterValue | null | undefined) =>
    wall === undefined
      ? 0
      : referenceAboveFloor(state, scene, wall, opening.centerDistance, heightReference);
  if (opening.kind === "door") {
    return doorValues({
      ...MOCK_DOOR_PRESETS,
      // A door without its own values reads as the old format, from the floor of the wall.
      heightReference: null,
      description: null,
      ...given,
      width: opening.width,
      height: roundCoordinate(opening.top - opening.bottom),
      thresholdHeight: roundCoordinate(opening.bottom - reference(given?.heightReference)),
      hingeSide: opening.hingeSide ?? "left",
      swingSide: opening.swingSide ?? "left",
      ...revealValues(opening),
    });
  }
  return windowValues({
    ...MOCK_WINDOW_PRESETS,
    description: null,
    ...given,
    width: opening.width,
    height: roundCoordinate(opening.top - opening.bottom),
    sillHeight: roundCoordinate(opening.bottom - reference(given?.heightReference)),
    exteriorSide: opening.exteriorSide ?? "left",
    ...revealValues(opening),
  });
}

/**
 * The kernel's hints „schmale Tür“ (#347) of every door of `state`, in the order of the scenes:
 * the clear width of a door below `minimumDoorClearWidth` of the Project Settings, with the
 * code the UI tells it by (`narrowDoor`). A door of exactly the minimum is wide enough.
 */
export function narrowDoorHints(state: MockProjectState): ProjectDiagnostic[] {
  const minimum = Number(state.projectInfo.minimumDoorClearWidth ?? MOCK_MINIMUM_DOOR_CLEAR_WIDTH);
  return state.project.scenes.flatMap((scene) =>
    openingsOf(scene).flatMap((opening) => {
      const clearWidth = Number(openingParameters(state, opening.entityId)?.clearWidth);
      return opening.kind === "door" && clearWidth < minimum - 1e-9
        ? [
            {
              severity: "warning" as const,
              entityId: opening.entityId,
              recordPath: openingRecordPath(opening),
              message: `door ${opening.entityId} has a clear width of ${clearWidth} m, below the minimum of ${minimum} m`,
              code: NARROW_DOOR,
            },
          ]
        : [];
    }),
  );
}

/**
 * The kernel's Validation Errors of the corners of every corner window of `state` (#440, see
 * `cornerErrors`), as it validates the project anew after every change: deleting, curving or
 * moving away its partner wall takes the L corner and is blocked (Review M5.1).
 */
export function cornerWindowErrors(state: MockProjectState): ProjectDiagnostic[] {
  const walls = state.project.scenes.flatMap((scene) => scene.walls);
  return state.project.scenes.flatMap((scene) =>
    openingsOf(scene).flatMap((opening) =>
      opening.kind === "window"
        ? cornerErrors(opening, openingParameters(state, opening.entityId) ?? {}, walls)
        : [],
    ),
  );
}

/** The heights of an opening, which the scene has as its edges above the floor of its wall. */
const EDGE_HEIGHTS: readonly string[] = ["sillHeight", "thresholdHeight", "headHeight"];

/**
 * The own values of the opening `id` for a comparison of two states: as they read, by key, but
 * those it has from its type and its heights, which the scene holds while they are measured from
 * the floor of its wall. The mock gives an opening the values it reads with its first change,
 * which changes none of them.
 */
export function comparedValues(state: MockProjectState, id: string): MockWindowParameters {
  const values = openingParameters(state, id) ?? {};
  const own = state.parameters.get(id) ?? {};
  const kind = findOpening(state, id)?.opening.kind ?? "window";
  const typed = own[TYPE_REF] == null ? [] : typeKeys(typeKindOf(kind));
  const computed = rulesOf(kind)
    .parameters.filter(({ readOnly }) => readOnly === true)
    .map(({ key }) => key);
  const inScene = (own.heightReference ?? "wallBase") === "wallBase" ? EDGE_HEIGHTS : [];
  return Object.fromEntries(
    Object.keys(values)
      .filter((key) => !typed.includes(key) || key in own)
      .filter((key) => !inScene.includes(key) && !computed.includes(key))
      .sort()
      .map((key) => [key, values[key] ?? null]),
  );
}

/**
 * `state` with the Layer and the Renovation Status each promoted detail has from its opening
 * (#647) at its entry in the Bauteil-Liste, for what asks every component for them.
 */
export function withInherited(state: MockProjectState): MockProjectState {
  const components = state.components?.map((entry) => {
    const host = findPart(state, entry.id)?.hostId;
    const values = host === undefined ? null : openingParameters(state, host);
    return values === null
      ? entry
      : {
          ...entry,
          layerRef: String(values.layerRef ?? ""),
          renovationStatus: String(values[MOCK_RENOVATION_STATUS] ?? "new"),
        };
  });
  return components === undefined ? state : { ...state, components };
}

/**
 * The kernel's Validation Errors of the promoted details of `state` (#647) its opening has not
 * got, e.g. because its type became one of empty windows, and of a second one of the same detail,
 * at the larger ID.
 */
export function partErrors(state: MockProjectState): ProjectDiagnostic[] {
  const parts = undrawnAmong(state.components)
    .map(({ id }) => findPart(state, id))
    .filter((part) => part !== null);
  return parts.flatMap(({ id, hostId, detail }): ProjectDiagnostic[] => {
    const values = openingParameters(state, hostId);
    const kind = findOpening(state, hostId)?.opening.kind;
    if (values === null) {
      return [];
    }
    const error = (message: string): ProjectDiagnostic => ({
      severity: "error",
      entityId: id,
      recordPath: objectRecordPath(state, id),
      message: `part ${id} ${message}`,
    });
    const earlier = parts.find(
      (other) => other.hostId === hostId && other.detail === detail && other.id < id,
    );
    return [
      ...(hasDetail(detail, values)
        ? []
        : [
            error(
              `is the detail ${detail.name}, which its ${kind} ${hostId} does not have: „Detail zurücknehmen“ takes it back`,
            ),
          ]),
      ...(earlier === undefined
        ? []
        : [
            {
              ...error(
                `is the detail ${detail.name} of ${kind} ${hostId} a second time, beside part ${earlier.id}`,
              ),
              code: "duplicatePart",
            },
          ]),
    ];
  });
}

/**
 * The kernel's warnings „Schiebetür läuft über das Wandende“ (#442) of every sliding door of
 * `state`: its leaf, from where it is closed (the rough opening and the overlap on either side) to
 * where it has run to, leaves the length of its wall; a warning, no block.
 */
export function slideBeyondWallHints(state: MockProjectState): ProjectDiagnostic[] {
  return state.project.scenes.flatMap((scene) =>
    openingsOf(scene).flatMap((opening) => {
      const values = openingParameters(state, opening.entityId);
      const wall = scene.walls.find(({ entityId }) => entityId === opening.hostId);
      // The leaf of a pocket door runs into its pocket (#443).
      if (
        opening.kind !== "door" ||
        values === null ||
        slidingKind(values) !== "surface" ||
        wall === undefined
      ) {
        return [];
      }
      const overlap = Number(values.overlap ?? 0);
      const closed = [
        opening.centerDistance - opening.width / 2 - overlap,
        opening.centerDistance + opening.width / 2 + overlap,
      ];
      const shift = slideTravel(opening.width, overlap) * (values.slideTo === "right" ? 1 : -1);
      const from = roundCoordinate(Math.min(closed[0], closed[0] + shift));
      const to = roundCoordinate(Math.max(closed[1], closed[1] + shift));
      const length = roundCoordinate(wallLength(wall));
      return from < -1e-9 || to > length + 1e-9
        ? [
            {
              severity: "warning" as const,
              entityId: opening.entityId,
              recordPath: openingRecordPath(opening),
              message: `door ${opening.entityId} slides beyond its wall ${opening.hostId}: its leaf runs from ${from} m to ${to} m of ${length} m`,
              code: SLIDE_BEYOND_WALL,
            },
          ]
        : [];
    }),
  );
}

/** The windows and doors of the project of `state` on a Layer `which` takes. */
export function openingsOnLayers(
  state: MockProjectState,
  which: (layer: MockAttributeEntry) => boolean,
): Set<string> {
  const layers = new Set(state.attributes.layer.filter(which).map((layer) => layer.id));
  return new Set(
    state.project.scenes
      .flatMap(openingsOf)
      .map(({ entityId }) => entityId)
      .filter((id) => {
        const layer = openingParameters(state, id)?.layerRef;
        return typeof layer === "string" && layers.has(layer);
      }),
  );
}

/**
 * The area of `opening` in the floor plan of its wall `wall`, like the core
 * (`WallOpening::plan_outline`): the rectangle between its ends, from the right face of the
 * wall to its left one, counter-clockwise from the right of the end nearer the start.
 */
export function openingOutline(opening: SceneOpening, wall: SceneWall): [number, number][] {
  const [from, to] = opening.ends;
  const length = Math.hypot(to[0] - from[0], to[1] - from[1]);
  if (length === 0) {
    return [];
  }
  const left = [-(to[1] - from[1]) / length, (to[0] - from[0]) / length];
  const side = (point: readonly [number, number], across: number): [number, number] => [
    point[0] + left[0] * across,
    point[1] + left[1] * across,
  ];
  const [right, leftFace] = facesAcrossAxis(wall);
  return [side(from, right), side(to, right), side(to, leftFace), side(from, leftFace)];
}

/**
 * Gesperrter Layer (#171) like the kernel: for the first window of `windows` that is or will
 * be on a locked Layer of `state`, the error „Das Fenster window-001 liegt auf dem gesperrten
 * Layer „Tragwerk““ at its record; none if no Layer is locked.
 */
export function lockErrors(
  state: MockProjectState,
  windows: readonly (readonly [SceneOpening, ParameterValue | null | undefined])[],
): ProjectDiagnostic[] {
  for (const [opening, layerRef] of windows) {
    const layer = state.attributes.layer.find(
      (entry) => entry.id === layerRef && entry.values.locked === true,
    );
    if (layer !== undefined) {
      return [
        {
          severity: "error",
          entityId: opening.entityId,
          recordPath: openingRecordPath(opening),
          message: `${opening.kind === "door" ? "Die Tür" : "Das Fenster"} ${opening.entityId} liegt auf dem gesperrten Layer „${String(layer.values.name ?? "")}“`,
        },
      ];
    }
  }
  return [];
}

/**
 * „Einstellungen ändern“ of the windows `entityIds` like the kernel: their rough opening, sill
 * height and exterior side move them in their walls, the other values they keep. An unknown key
 * or Renovation Status is the kernel's error; a window on a locked Layer and a window that then
 * overlaps another opening of its wall block the change in its wording.
 */
export function changeOpenings(entityIds: string[], settings: ParameterSetting[]): MockChange {
  return (state) => {
    if (entityIds.length === 0) {
      return invalid("invalid change: changing the settings needs at least one component");
    }
    // Doors by the rules of the door (#335), else those of the window.
    const kind = findOpening(state, entityIds[0])?.opening.kind ?? "window";
    const rules = rulesOf(kind);
    const unknown = settings.find(
      ({ key }) => !rules.parameters.some((parameter) => parameter.key === key),
    );
    if (unknown !== undefined) {
      return invalid(`invalid change: ${unknown.key} is no parameter of a ${kind}`);
    }
    const computed = settings.find(
      ({ key, value }) =>
        value !== null &&
        rules.parameters.some((parameter) => parameter.key === key && parameter.readOnly),
    );
    if (computed !== undefined) {
      return invalid(`invalid change: ${computed.key} of a ${kind} is computed and cannot be set`);
    }
    for (const setting of settings) {
      const message = setting.key === MOCK_RENOVATION_STATUS ? renovationStatusError(setting) : null;
      if (message !== null) {
        return invalid(message);
      }
    }
    const after = new Map(state.parameters);
    // The values as they resolve, which the checks go by (#344).
    const resolvedById = new Map<string, MockWindowParameters>();
    const moved = new Map<string, SceneOpening>();
    for (const id of entityIds) {
      const values = openingParameters(state, id);
      const found = findOpening(state, id);
      if (values === null || found === null) {
        return invalid(`invalid change: ${id} is no 3D Object of the project`);
      }
      let next: MockWindowParameters = { ...values };
      // In the order of the fields, like the kernel: the mullions and transoms of a division
      // before its fields, which take their places (#341); a door by its own fields (#336).
      for (const { key, value } of kind === "door" ? inDoorFieldOrder(settings) : inFieldOrder(settings)) {
        next = rules.write(next, key, key === "description" && value === "" ? null : value);
      }
      // Typ zuweisen (#344): the values of the new type where the opening keeps none.
      if (settings.some(({ key }) => key === TYPE_REF)) {
        next = {
          ...rules.presets,
          description: null,
          ...typeValues(state.attributes, found.opening.kind, next[TYPE_REF]),
          ...ownValues(state, id, next, settings, found.opening.kind),
        };
      }
      // A setting whose condition does not hold afterwards, like the kernel (#333).
      const message = conditionError(rules.parameters, rules.read(next), id, settings);
      if (message !== null) {
        return invalid(message);
      }
      const lost = lostPart(state, id, rules.read(next));
      if (lost !== undefined) {
        return invalid(partStays(lost));
      }
      // The top edge is stored once it is set or the anchor moves to the top (#334); until
      // then the core reads it from the bottom edge and the height.
      if (
        next.headHeight !== undefined &&
        !settings.some(({ key }) => key === "headHeight") &&
        !settings.some(({ key, value }) => key === "heightAnchor" && value === "top") &&
        state.parameters.get(id)?.headHeight === undefined
      ) {
        delete next.headHeight;
      }
      resolvedById.set(id, next);
      after.set(id, ownValues(state, id, next, settings, found.opening.kind));
      const side = (value: ParameterValue | null | undefined) => (value === "right" ? "right" : "left");
      const isDoor = found.opening.kind === "door";
      // The value stands at the fixed edge: the anchor at the top fixes the top edge, so that
      // a new height moves the bottom one (#334). Of the references the mock knows only the
      // top of the slab below the opening (#348): it measures the others from the floor of the
      // wall.
      const edges = rules.read(next);
      const wall = found.scene.walls.find(({ entityId }) => entityId === found.opening.hostId);
      const reference =
        wall === undefined
          ? 0
          : referenceAboveFloor(
              state,
              found.scene,
              wall,
              found.opening.centerDistance,
              edges.heightReference,
            );
      const bottom = roundCoordinate(
        (edges.heightAnchor === "top"
          ? Number(edges.headHeight) - Number(next.height)
          : Number(isDoor ? next.thresholdHeight : next.sillHeight)) + reference,
      );
      const opening: SceneOpening = { ...found.opening };
      delete opening.reveal;
      delete opening.shape;
      delete opening.archRise;
      delete opening.corner;
      const reveal = sceneReveal(next);
      // The corner of a corner window as its values now are (#441).
      const corner =
        isDoor || edges.corner !== true
          ? undefined
          : sceneCorner(opening, found.scene.walls, {
              end: edges["corner.end"] === "start" ? "start" : "end",
              legWidth: Number(edges["corner.legWidth"]),
              post: edges["corner.post"] === false ? null : Number(edges["corner.post.width"]),
            });
      moved.set(id, {
        ...opening,
        width: Number(next.width),
        bottom,
        top: roundCoordinate(bottom + Number(next.height)),
        ...(isDoor
          ? { hingeSide: side(next.hingeSide), swingSide: side(next.swingSide) }
          : { exteriorSide: side(next.exteriorSide), ...sceneShape(next) }),
        ...(reveal === undefined ? {} : { reveal }),
        ...(corner === undefined ? {} : { corner }),
      });
    }
    const errors = lockErrors(
      state,
      entityIds.flatMap((id): [SceneOpening, ParameterValue | null | undefined][] => {
        const opening = moved.get(id)!;
        return [
          [opening, openingParameters(state, id)?.layerRef],
          [opening, after.get(id)?.layerRef],
        ];
      }),
    );
    const scenes = state.project.scenes.map((scene) =>
      scene.openings === undefined || scene.openings === null
        ? scene
        : { ...scene, openings: scene.openings.map((opening) => moved.get(opening.entityId) ?? opening) },
    );
    // The reveal its wall cannot have (#343).
    for (const [id, opening] of moved) {
      const wall = scenes
        .flatMap((scene) => scene.walls)
        .find(({ entityId }) => entityId === opening.hostId);
      if (wall !== undefined) {
        errors.push(...revealErrors(opening, wall, after.get(id) ?? {}, openingRecordPath(opening)));
      }
    }
    // Each pair once, also of two windows that both change.
    for (const opening of moved.values()) {
      const scene = scenes.find((candidate) => openingsOf(candidate).includes(opening));
      for (const error of overlapErrors(
        opening,
        scene === undefined ? [] : openingsOf(scene),
        scene?.walls,
      )) {
        if (!errors.some(({ message }) => message === error.message)) {
          errors.push(error);
        }
      }
    }
    for (const [id, opening] of moved) {
      const values = resolvedById.get(id) ?? {};
      errors.push(...rulesOf(opening.kind).boundErrors(opening, values));
      if (opening.kind === "window") {
        const walls = scenes.flatMap((scene) => scene.walls);
        errors.push(...cornerErrors(opening, values, walls));
      }
      const missingType = typeRefError(
        state.attributes,
        opening,
        values[TYPE_REF],
        openingRecordPath(opening),
      );
      if (missingType !== null) {
        errors.push(missingType);
      }
      errors.push(...partMaterialErrors(state.attributes, opening, after.get(id) ?? {}));
    }
    if (errors.length > 0) {
      return blockedBy(errors, { ...state, project: { ...state.project, scenes }, parameters: after });
    }
    return changedTo({ ...state, project: { ...state.project, scenes }, parameters: after });
  };
}

/**
 * What the record of the opening `id` of `kind` keeps of its values `next` after `settings`, as
 * the kernel writes it (#344): without a type every value; giving it a type takes from it every
 * value a type holds (Typ zuweisen); with a type it keeps of those only what it had and what
 * `settings` set.
 */
function ownValues(
  state: MockProjectState,
  id: string,
  next: MockWindowParameters,
  settings: readonly ParameterSetting[],
  kind: SceneOpening["kind"],
): MockWindowParameters {
  if (next[TYPE_REF] === null || next[TYPE_REF] === undefined) {
    return next;
  }
  const keys = typeKeys(typeKindOf(kind));
  // Like the kernel, the type is given after every other setting of the change.
  const assigned = settings.some(({ key }) => key === TYPE_REF);
  const kept = new Set(
    assigned
      ? []
      : [...Object.keys(state.parameters.get(id) ?? {}), ...settings.map(({ key }) => key)],
  );
  return Object.fromEntries(
    Object.entries(next).filter(([key]) => !keys.includes(key) || kept.has(key)),
  );
}

/**
 * „Spritze“ of the window `entityId` like the core: the presets `saved` of the window (the
 * standard ones where it saved none, never a description), those that change it, as
 * {@link changeOpenings}. A window that already has them changes nothing.
 */
export function sprayOpening(
  entityId: string,
  saved: Readonly<Record<string, ParameterValue | null>>,
): MockChange {
  return (state, numbers) => {
    const values = openingParameters(state, entityId);
    if (values === null) {
      return invalid(`invalid change: ${entityId} is no 3D Object of the project`);
    }
    const rules = rulesOf(findOpening(state, entityId)?.opening.kind ?? "window");
    const settings = rules.presetParameters.map(({ key }) => ({
      key,
      value: key in saved ? (saved[key] ?? null) : (rules.presets[key] ?? null),
    })).filter(
      ({ key, value }) =>
        value !== null && JSON.stringify(value) !== JSON.stringify(values[key] ?? null),
    );
    if (settings.length === 0) {
      return noChange();
    }
    return changeOpenings([entityId], settings)(state, numbers);
  };
}
