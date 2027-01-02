import type { ProjectState, StoreyScene } from "../BackendClient";
import type { ComponentRecord, DisplayChange, SceneDisplay, ScenePlace } from "../bindings";
import { piecesOf, placedScenes, placeName, recordsOf, recordsOfModel } from "../DisplayChange";
import type { ShownPlans } from "../ShownPlans";
import { MockDeferredScenes } from "./DeferredScenes";

/*
 * What another setting of a view answers in the mock (#666, ADR 0024), like
 * `scene/display_change.rs` in the core: what is drawn otherwise than in the state that went out
 * last, with the data of a component only while the UI does not have it.
 */

/**
 * What of the open project went out last, and what the UI has of its components since. One for all
 * projects of the mock, as the `sceneRevision` never goes back.
 */
export class MockSentState {
  #state: ProjectState | null = null;
  /** The `sceneRevision` of `#state`, and of the last one that went out whole. */
  #revision = 0;
  #knownSince = 0;
  /** `null` right after a whole state. */
  #known: Known | null = null;
  /** What is drawn so far; `null` if every answer has all of it. */
  readonly #deferred: MockDeferredScenes | null;

  /** With `defers`, it puts off what the app does not show, like the desktop app (#667). */
  constructor(defers = false) {
    this.#deferred = defers ? new MockDeferredScenes() : null;
  }

  /** Another project is opened. */
  opens(): void {
    this.#deferred?.opens();
  }

  /** What the app shows from now on. */
  show(shown: ShownPlans): void {
    this.#deferred?.show(shown);
  }

  /** The Saved View `id` is opened. */
  showView(id: string): void {
    this.#deferred?.showView(id);
  }

  /** The next piece of the complete state `full` that did not go out yet. */
  next(full: ProjectState): DisplayChange {
    return this.#changeTo(this.#deferred?.next(full) ?? full);
  }

  /** The complete state `full` goes out, as far as it is drawn; it gives that back. */
  whole(full: ProjectState): ProjectState {
    const state = this.#deferred?.answer(full) ?? full;
    this.#goesOut(state);
    this.#knownSince = this.#revision;
    this.#known = null;
    return state;
  }

  /**
   * `state` goes out next; its `sceneRevision` is a new one if anything in it is, but for the
   * number of the missing bodies.
   */
  #goesOut(state: ProjectState): void {
    state.sceneRevision = this.#revision;
    if (!same(withoutBodies(this.#state), withoutBodies(state))) {
      this.#revision += 1;
      state.sceneRevision = this.#revision;
    }
    this.#state = state;
  }

  /**
   * What the complete state `full` draws otherwise than what went out last, as far as it is drawn;
   * the UI has it from now on.
   */
  change(full: ProjectState): DisplayChange {
    return this.#changeTo(this.#deferred?.answer(full) ?? full);
  }

  #changeTo(after: ProjectState): DisplayChange {
    const before = this.#state ?? after;
    const known = (this.#known ??= new Known(before));
    const basedOn = this.#revision;
    this.#goesOut(after);
    const was = new Map(placedScenes(before).map(({ place, scene }) => [placeName(place), scene]));
    const is = placedScenes(after);
    const there = new Set(is.map(({ place }) => placeName(place)));
    const scenes = is
      .filter(({ place, scene }) => !same(was.get(placeName(place)), scene))
      .map(({ place, scene }) => known.display(place, scene));
    const { geometryHints, storeys, views = [], savedViews = [], renovationFilter = "" } = after;
    return structuredClone({
      sceneRevision: this.#revision,
      basedOn,
      knownSince: this.#knownSince,
      scenes,
      gone: placedScenes(before)
        .map(({ place }) => place)
        .filter((place) => !there.has(placeName(place))),
      ...(same(before.allStoreysScene, after.allStoreysScene) ? {} : { model: known.model(after) }),
      ...(after.pending == null ? {} : { pending: after.pending }),
      geometryHints,
      storeys,
      views,
      savedViews,
      renovationFilter,
    });
  }
}

/** What the UI has of the components since the last whole state. */
class Known {
  readonly #records = new Map<string, ComponentRecord>();
  readonly #pieces = new Set<string>();

  constructor(state: ProjectState) {
    for (const { place, scene } of placedScenes(state)) {
      this.display(place, scene);
    }
    this.model(state);
  }

  display(place: ScenePlace, scene: StoreyScene): SceneDisplay {
    const { storeyId, surfaces, hatchPatterns, pens, lineTypes, penSetId = null } = scene;
    const { planKeys: keys, appearances } = scene;
    const planKeys = keys ?? [];
    const shown = shownIn(scene);
    return {
      place,
      storeyId,
      planKeys,
      ...(same(shown, planKeys.map(({ entityId }) => entityId)) ? {} : { shown }),
      parts: scene.parts,
      surfaces,
      hatchPatterns,
      pens,
      lineTypes,
      penSetId,
      ...(appearances == null ? {} : { appearances }),
      records: this.#new(recordsOf(scene)),
      pieces: piecesOf(scene).filter(({ piecesKey }) => {
        const isNew = !this.#pieces.has(piecesKey);
        this.#pieces.add(piecesKey);
        return isNew;
      }),
    };
  }

  model(state: ProjectState): NonNullable<DisplayChange["model"]> {
    const { parts, meshes, surfaces, planHiddenSlabs, planHiddenOpenings } = state.allStoreysScene;
    const idsOf = (parts: readonly { entityId: string }[] = []) => [
      ...new Set(parts.map(({ entityId }) => entityId)),
    ];
    return {
      shown: idsOf(meshes),
      parts,
      surfaces,
      planHiddenSlabs: idsOf(planHiddenSlabs),
      planHiddenOpenings: idsOf(planHiddenOpenings),
      records: this.#new(recordsOfModel(state, this.#records)),
    };
  }

  /** Those of `records` the UI does not have like this, which it has from now on. */
  #new(records: ReadonlyMap<string, ComponentRecord>): ComponentRecord[] {
    return [...records.values()].filter((record) => {
      const isNew = !same(this.#records.get(record.entityId), record);
      this.#records.set(record.entityId, record);
      return isNew;
    });
  }
}

/** The IDs of the components of `scene` in an order all its lists have, that of the meshes first. */
function shownIn(scene: StoreyScene): string[] {
  const shown: string[] = [];
  const { meshes, walls, slabs, openings, stairs } = scene;
  for (const list of [meshes, walls, slabs ?? [], openings ?? [], stairs ?? []]) {
    let before = -1;
    for (const { entityId } of list) {
      let index = shown.indexOf(entityId);
      if (index < 0) {
        index = before + 1;
        shown.splice(index, 0, entityId);
      }
      before = index;
    }
  }
  return shown;
}

/** `state` without the number of the bodies it lacks. */
const withoutBodies = (state: ProjectState | null): ProjectState | null =>
  state?.pending == null ? state : { ...state, pending: { ...state.pending, bodies: 0 } };

/** Whether both are the same as JSON, whatever the order of their fields. */
function same(one: unknown, other: unknown): boolean {
  return textOf(one) === textOf(other);
}

const textOf = (value: unknown): string | undefined =>
  JSON.stringify(value, (_, part: unknown) =>
    typeof part === "object" && part !== null && !Array.isArray(part)
      ? Object.fromEntries(Object.entries(part).sort(([a], [b]) => (a < b ? -1 : 1)))
      : part,
  );
