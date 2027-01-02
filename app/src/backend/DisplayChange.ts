import type { ProjectState, StoreyScene } from "./BackendClient";
import type {
  ComponentPieces,
  ComponentRecord,
  DisplayChange,
  SceneDisplay,
  ScenePlace,
} from "./bindings";

/*
 * The answer to another setting of a view (#666, ADR 0024) names only what is drawn otherwise. Here
 * it becomes the whole state again. The core counts along what the UI has of the components
 * (`KnownComponents` in `scene/display_change.rs`), so both sides must go through a state in the
 * same order: that of `placedScenes`, then 3D. Whether a change fits to the state the UI has, both
 * tell by the `sceneRevision`.
 */

/** Every floor plan of `state` with its place, in the order both sides go through them. */
export function placedScenes(state: ProjectState): { place: ScenePlace; scene: StoreyScene }[] {
  return [
    ...state.scenes.map((scene) => ({
      place: { kind: "storey", id: scene.storeyId } as const,
      scene,
    })),
    ...(state.viewScenes ?? []).flatMap(({ viewId, scene, sceneBelow = null }) => [
      { place: { kind: "view", id: viewId } as const, scene },
      ...(sceneBelow === null
        ? []
        : [{ place: { kind: "belowView", id: viewId } as const, scene: sceneBelow }]),
    ]),
    ...(state.scenesBelow ?? []).map(({ storeyId, scene }) => ({
      place: { kind: "belowStorey", id: storeyId } as const,
      scene,
    })),
  ];
}

/** Names `place` among those of a state. */
export const placeName = ({ kind, id }: ScenePlace): string => `${kind} ${id}`;

/** What `scene` says of each of its components beside the floor plan, by ID. */
export function recordsOf(scene: StoreyScene): Map<string, ComponentRecord> {
  const records = new Map<string, ComponentRecord>();
  const of = (entityId: string) => entryOf(records, entityId, () => ({ entityId, meshes: [] }));
  scene.meshes.forEach((mesh) => of(mesh.entityId).meshes.push(mesh));
  scene.walls.forEach((wall) => (of(wall.entityId).wall = wall));
  scene.slabs?.forEach((slab) => (of(slab.entityId).slab = slab));
  scene.openings?.forEach((opening) => (of(opening.entityId).opening = opening));
  scene.stairs?.forEach((stair) => (of(stair.entityId).stair = stair));
  return records;
}

/**
 * What the 3D scene of `state` says of each of its components, by ID, with what is `known` of it
 * beside: 3D itself says more than the meshes only of what no floor plan shows.
 */
export function recordsOfModel(
  { allStoreysScene }: ProjectState,
  known: ReadonlyMap<string, ComponentRecord>,
): Map<string, ComponentRecord> {
  const records = new Map<string, ComponentRecord>();
  const of = (entityId: string) =>
    entryOf(records, entityId, () => ({ ...known.get(entityId), entityId, meshes: [] }));
  allStoreysScene.meshes.forEach((mesh) => of(mesh.entityId).meshes.push(mesh));
  allStoreysScene.planHiddenSlabs?.forEach((slab) => (of(slab.entityId).slab = slab));
  allStoreysScene.planHiddenOpenings?.forEach(
    (opening) => (of(opening.entityId).opening = opening),
  );
  return records;
}

/** The pieces of the floor plan `scene` of each component that has a Plan Key with a name for them. */
export function piecesOf(scene: StoreyScene): ComponentPieces[] {
  const byId = new Map<string, ComponentPieces>();
  for (const { entityId, piecesKey = null } of scene.planKeys ?? []) {
    if (piecesKey !== null) {
      byId.set(entityId, { piecesKey, cutPolygons: [], outlines: [], lines: [] });
    }
  }
  scene.cutPolygons.forEach((polygon) => byId.get(polygon.entityId)?.cutPolygons.push(polygon));
  scene.outlines.forEach((outline) => byId.get(outline.entityId)?.outlines.push(outline));
  scene.lines.forEach((line) => byId.get(line.entityId)?.lines.push(line));
  return [...byId.values()];
}

/** What the UI has of the components since the last whole state. */
class KnownComponents {
  /** The `sceneRevision` of that state. */
  readonly since: number;
  readonly #records = new Map<string, ComponentRecord>();
  readonly #pieces = new Map<string, ComponentPieces>();

  constructor(state: ProjectState) {
    this.since = state.sceneRevision;
    for (const { scene } of placedScenes(state)) {
      this.learn(recordsOf(scene).values(), piecesOf(scene));
    }
    this.learn(recordsOfModel(state, this.#records).values());
  }

  learn(records: Iterable<ComponentRecord>, pieces: Iterable<ComponentPieces> = []): void {
    for (const record of records) {
      this.#records.set(record.entityId, record);
    }
    for (const piece of pieces) {
      this.#pieces.set(piece.piecesKey, piece);
    }
  }

  /** The data of the component `entityId`; throws {@link Unknown} without it. */
  record(entityId: string): ComponentRecord {
    return known(this.#records.get(entityId));
  }

  /** The pieces `piecesKey`; throws {@link Unknown} without them. */
  pieces(piecesKey: string | null | undefined): ComponentPieces {
    return known(this.#pieces.get(piecesKey ?? ""));
  }
}

/** A change names something the UI does not have. */
class Unknown extends Error {}

function known<T>(value: T | undefined | null): T {
  if (value === undefined || value === null) {
    throw new Unknown();
  }
  return value;
}

/**
 * The state of the project that came last, and what the answers since then changed of it. All it
 * gives shares what stayed the same with the state before; none of it is ever changed.
 */
export class LastState {
  #state: ProjectState | null = null;
  #known: KnownComponents | null = null;

  /** The whole state `state` came. */
  take(state: ProjectState): void {
    this.#state = state;
    this.#known = null;
  }

  /** No project is open any more: until the next whole state no change fits. */
  forget(): void {
    this.#state = null;
    this.#known = null;
  }

  /**
   * The state after `change`; `null` if that is not made for the state that came last, e.g. since
   * an answer before it is still on its way, or names something nobody has. Then only a whole
   * state helps, and the last one stays as it is.
   */
  after(change: DisplayChange): ProjectState | null {
    const before = this.#state;
    if (before === null || change.basedOn !== before.sceneRevision) {
      return null;
    }
    if (change.knownSince === before.sceneRevision) {
      this.#known = new KnownComponents(before);
    }
    if (this.#known?.since !== change.knownSince) {
      return null;
    }
    try {
      this.#state = applied(before, change, this.#known);
      return this.#state;
    } catch (error) {
      if (!(error instanceof Unknown)) {
        throw error;
      }
      this.#known = null;
      return null;
    }
  }
}

function applied(
  before: ProjectState,
  change: DisplayChange,
  components: KnownComponents,
): ProjectState {
  const { sceneRevision, geometryHints, storeys, views, savedViews, renovationFilter } = change;
  // One after the other, before 3D: each may name data that came with one before it.
  const drawn = new Map(
    change.scenes.map((display) => [
      placeName(display.place),
      { place: display.place, scene: sceneOf(display, components) },
    ]),
  );
  const at = (kind: ScenePlace["kind"], id: string) => drawn.get(placeName({ kind, id }))?.scene;
  const gone = new Set(change.gone.map(placeName));
  const isGone = (kind: ScenePlace["kind"], id: string) => gone.has(placeName({ kind, id }));

  const below = new Map((before.scenesBelow ?? []).map(({ storeyId, scene }) => [storeyId, scene]));
  change.gone.forEach(({ kind, id }) => kind === "belowStorey" && below.delete(id));
  drawn.forEach(({ place, scene }) => {
    if (place.kind === "belowStorey") {
      below.set(place.id, scene);
    }
  });
  const scenesBelow = storeys.flatMap(({ id }) => {
    const scene = below.get(id);
    return scene === undefined ? [] : [{ storeyId: id, scene }];
  });
  const state: ProjectState = {
    ...before,
    sceneRevision,
    geometryHints,
    storeys,
    views,
    savedViews,
    renovationFilter,
    scenes: before.scenes.map((scene) => at("storey", scene.storeyId) ?? scene),
    viewScenes: (before.viewScenes ?? []).map((view) => {
      const { viewId } = view;
      const scene = at("view", viewId) ?? view.scene;
      const sceneBelow =
        at("belowView", viewId) ?? (isGone("belowView", viewId) ? null : view.sceneBelow) ?? null;
      return scene === view.scene && sceneBelow === (view.sceneBelow ?? null)
        ? view
        : { viewId, scene, ...(sceneBelow === null ? {} : { sceneBelow }) };
    }),
    scenesBelow,
    allStoreysScene: modelOf(change, components) ?? before.allStoreysScene,
  };
  if (scenesBelow.length === 0) {
    delete state.scenesBelow;
  }
  return state;
}

/** The 3D scene of `change`; `null` if it is as before. */
function modelOf(
  { model = null }: DisplayChange,
  components: KnownComponents,
): ProjectState["allStoreysScene"] | null {
  if (model === null) {
    return null;
  }
  components.learn(model.records);
  const planHiddenSlabs = model.planHiddenSlabs.map((id) => known(components.record(id).slab));
  const planHiddenOpenings = model.planHiddenOpenings.map((id) =>
    known(components.record(id).opening),
  );
  return {
    meshes: model.shown.flatMap((id) => components.record(id).meshes),
    surfaces: model.surfaces,
    ...(planHiddenSlabs.length === 0 ? {} : { planHiddenSlabs }),
    ...(planHiddenOpenings.length === 0 ? {} : { planHiddenOpenings }),
  };
}

/** The floor plan `display` with the data and the pieces of its components. */
function sceneOf(display: SceneDisplay, components: KnownComponents): StoreyScene {
  components.learn(display.records, display.pieces);
  const { planKeys, appearances = null } = display;
  const records = (display.shown ?? planKeys.map(({ entityId }) => entityId)).map((id) =>
    components.record(id),
  );
  const pieces = planKeys.map(({ piecesKey }) => components.pieces(piecesKey));
  const all = <T>(of: (record: ComponentRecord) => T | null | undefined): T[] =>
    records.flatMap((record) => of(record) ?? []);
  return {
    storeyId: display.storeyId,
    meshes: records.flatMap(({ meshes }) => meshes),
    walls: all(({ wall }) => wall),
    surfaces: display.surfaces,
    cutPolygons: pieces.flatMap(({ cutPolygons }) => cutPolygons),
    outlines: pieces.flatMap(({ outlines }) => outlines),
    hatchPatterns: display.hatchPatterns,
    pens: display.pens,
    lines: pieces.flatMap(({ lines }) => lines),
    lineTypes: display.lineTypes,
    penSetId: display.penSetId,
    slabs: all(({ slab }) => slab),
    ...(appearances === null ? {} : { appearances }),
    openings: all(({ opening }) => opening),
    stairs: all(({ stair }) => stair),
    planKeys,
  };
}

function entryOf<Entry>(entries: Map<string, Entry>, id: string, made: () => Entry): Entry {
  let entry = entries.get(id);
  if (entry === undefined) {
    entry = made();
    entries.set(id, entry);
  }
  return entry;
}
