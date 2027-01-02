import type { ProjectState, StoreyScene } from "./BackendClient";
import type {
  ComponentPieces,
  ComponentRecord,
  DisplayChange,
  PendingScenes,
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

/**
 * `state`, with the bodies of `before` in 3D for components whose own are not built yet (#667), so
 * that a changed wall does not vanish from the model until its new body is there. Only for those 3D
 * still shows, so a deleted or hidden one goes at once, and only with every body of it that `has`
 * the geometry: without it no view could show the state.
 */
function withBodiesOf(
  before: ProjectState | null,
  state: ProjectState,
  has: (meshKey: string) => boolean,
): ProjectState {
  if (state.pending?.model !== true || before?.folder !== state.folder) {
    return state;
  }
  const { parts, meshes, surfaces } = state.allStoreysScene;
  const missing = new Set(parts.map(({ entityId }) => entityId));
  meshes.forEach(({ entityId }) => missing.delete(entityId));
  const old = before.allStoreysScene.meshes.filter(({ entityId }) => missing.has(entityId));
  old.filter(({ meshKey }) => !has(meshKey)).forEach(({ entityId }) => missing.delete(entityId));
  const kept = old.filter(({ entityId }) => missing.has(entityId));
  if (kept.length === 0) {
    return state;
  }
  const named = new Set(surfaces.map(({ id }) => id));
  return {
    ...state,
    allStoreysScene: {
      ...state.allStoreysScene,
      meshes: [...meshes, ...kept],
      surfaces: [
        ...surfaces,
        ...before.allStoreysScene.surfaces.filter(({ id }) => !named.has(id)),
      ],
    },
  };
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
  /** As the core has it, which counts along by it. */
  #state: ProjectState | null = null;
  #known: KnownComponents | null = null;
  /** The same for the views, see {@link shown}. */
  #shown: ProjectState | null = null;
  /** The last one before it with the geometry of all its bodies, see {@link #show}. */
  #withBodies: ProjectState | null = null;
  readonly #hasGeometry: (meshKey: string) => boolean;

  /** `hasGeometry` says whether the numbers of a mesh are there, see {@link take}. */
  constructor(hasGeometry: (meshKey: string) => boolean = () => true) {
    this.#hasGeometry = hasGeometry;
  }

  /** What the views show of it, the same object until the next one; `null` without a project. */
  get shown(): ProjectState | null {
    return this.#shown;
  }

  /** What the last state lacks now, also after a step that drew nothing; `null` if nothing. */
  get pending(): PendingScenes | null {
    return this.#state?.pending ?? null;
  }

  /**
   * The whole state `state` came; what the views show of it. If it `continues` the last one, as
   * after a change, 3D keeps the old bodies of what it builds anew (#667). Any other state, e.g. of
   * another branch, may have quite another component under the same ID.
   */
  take(state: ProjectState, continues = false): ProjectState {
    this.#known = null;
    return this.#show(state, continues);
  }

  #show(state: ProjectState, continues: boolean): ProjectState {
    this.#state = state;
    const before = this.#shown;
    if (!continues) {
      this.#withBodies = null;
      this.#shown = state;
      return state;
    }
    if (before?.allStoreysScene.meshes.every(({ meshKey }) => this.#hasGeometry(meshKey))) {
      this.#withBodies = before;
    }
    // The one before may have a new body that is still on its way here: then the one before that.
    this.#shown = [before, this.#withBodies].reduce<ProjectState>(
      (shown, from) => withBodiesOf(from, shown, this.#hasGeometry),
      state,
    );
    return this.#shown;
  }

  /** No project is open any more: until the next whole state no change fits. */
  forget(): void {
    this.#state = null;
    this.#shown = null;
    this.#withBodies = null;
    this.#known = null;
  }

  /**
   * The state after `change`, for the views; `null` if that is not made for the state that came
   * last, e.g. since an answer before it is still on its way, or names something nobody has. Then
   * only a whole state helps, and the last one stays as it is.
   */
  after(change: DisplayChange): ProjectState | null {
    const before = this.#state;
    if (before === null || change.basedOn !== before.sceneRevision) {
      return null;
    }
    if (change.sceneRevision === change.basedOn && samePlaces(before.pending, change.pending)) {
      // Only some bodies more, whose scenes come with the last of them (#667).
      this.#state = { ...before, pending: change.pending };
      return this.#shown;
    }
    if (change.knownSince === before.sceneRevision) {
      this.#known = new KnownComponents(before);
    }
    if (this.#known?.since !== change.knownSince) {
      return null;
    }
    try {
      return this.#show(applied(before, change, this.#known), true);
    } catch (error) {
      if (!(error instanceof Unknown)) {
        throw error;
      }
      this.#known = null;
      return null;
    }
  }
}

/** Whether floor plans and bodies are missing in both, whatever the number of the bodies. */
function samePlaces(
  before: PendingScenes | null | undefined,
  after: PendingScenes | null | undefined,
): boolean {
  return (
    before != null &&
    after != null &&
    before.model === after.model &&
    before.plans.length === after.plans.length &&
    before.plans.every((place, index) => placeName(place) === placeName(after.plans[index]!))
  );
}

/** Whether exactly the same is missing in both: then nothing was drawn between them. */
export function samePending(before: PendingScenes | null, after: PendingScenes | null): boolean {
  return samePlaces(before, after) && before?.bodies === after?.bodies;
}

function applied(
  before: ProjectState,
  change: DisplayChange,
  components: KnownComponents,
): ProjectState {
  const { sceneRevision, geometryHints, storeys, views, savedViews, renovationFilter } = change;
  const { pending = null } = change;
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
  if (pending === null) {
    delete state.pending;
  } else {
    state.pending = pending;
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
    parts: model.parts,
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
    parts: display.parts,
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
