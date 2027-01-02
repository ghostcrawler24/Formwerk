import type { ProjectState, StoreyScene } from "../BackendClient";
import type { PendingScenes, ScenePlace } from "../bindings";
import { placedScenes, placeName } from "../DisplayChange";
import { placeBelow, type ShownPlans } from "../ShownPlans";
import { MOCK_EMPTY_PLAN } from "./Scene";

/** How many bodies the mock builds with one `drawPending`. */
const BODIES_PER_STEP = 2;

/**
 * What the mock has drawn of the scenes of the open project (#667), like the core of the desktop app
 * once it puts off what nobody sees: the floor plans shown are there with every answer, the others
 * and all bodies come piece by piece with `drawPending`. What did not change since it was drawn is
 * there at once.
 */
export class MockDeferredScenes {
  /** What the app shows; `null` until it says so. */
  #shown: ShownPlans | null = null;
  /** The Saved Views opened since. */
  #opened: ScenePlace[] = [];
  /** Each floor plan as it was drawn last, without its meshes, by its place. */
  readonly #plans = new Map<string, string>();
  /** The Mesh Keys of the bodies that are built, and of those built since without their scenes. */
  readonly #bodies = new Set<string>();
  readonly #building = new Set<string>();

  /** Another project is opened: nothing of it is drawn, nor does the app say what it shows. */
  opens(): void {
    this.#shown = null;
    this.#opened = [];
    this.#plans.clear();
    this.#bodies.clear();
    this.#building.clear();
  }

  show(shown: ShownPlans): void {
    this.#shown = shown;
    this.#opened = [];
  }

  /** The Saved View `id` is opened and so shown, beside what is shown until the app says more. */
  showView(id: string): void {
    this.#opened.push({ kind: "view", id }, { kind: "belowView", id });
  }

  /** The answer with the complete state `full`: the floor plans shown are drawn for it. */
  answer(full: ProjectState): ProjectState {
    const shown = new Set(this.#places(full).map(placeName));
    for (const { place, scene } of placedScenes(full)) {
      if (shown.has(placeName(place))) {
        this.#plans.set(placeName(place), planOf(scene));
      }
    }
    return this.#drawnOf(full);
  }

  /** The state after the next piece of `full` that is missing. */
  next(full: ProjectState): ProjectState {
    const { pending } = this.#drawnOf(full);
    if (pending == null) {
      return this.#drawnOf(full);
    }
    const shown = this.#places(full).map(placeName);
    const visible = pending.plans.find((place) => shown.includes(placeName(place)));
    const plan = visible ?? (pending.model && this.#shown?.model === true ? null : pending.plans[0]);
    if (plan == null) {
      this.#build(full);
    } else {
      const { scene } = placedScenes(full).find(
        ({ place }) => placeName(place) === placeName(plan),
      )!;
      this.#plans.set(placeName(plan), planOf(scene));
    }
    return this.#drawnOf(full);
  }

  /** The places of the floor plans shown in `full`; before the app says so, those it opens with. */
  #places(full: ProjectState): ScenePlace[] {
    const first =
      full.storeys.find(({ elevation }) => elevation === 0) ??
      [...full.storeys].sort((a, b) => a.elevation - b.elevation)[0];
    const places =
      this.#shown?.places ??
      (first === undefined
        ? []
        : [
            { kind: "storey", id: first.id } as const,
            { kind: "belowStorey", id: first.id } as const,
          ]);
    // What shows through may be the floor plan of the Storey below itself.
    return [...places, ...this.#opened].flatMap((place): ScenePlace[] => {
      const { kind, id } = place;
      if (kind === "belowStorey") {
        return [placeBelow(full, id, null) ?? place];
      }
      const view = full.viewScenes?.find(({ viewId }) => viewId === id);
      return kind === "belowView" && view !== undefined
        ? [placeBelow(full, view.scene.storeyId, id) ?? place]
        : [place];
    });
  }

  /** Builds some of the missing bodies; they count once all are there. */
  #build(full: ProjectState): void {
    const missing = this.#missing(full);
    const now = [...missing.values()].slice(0, BODIES_PER_STEP);
    now.flat().forEach((key) => this.#building.add(key));
    if (now.length === missing.size) {
      this.#building.forEach((key) => this.#bodies.add(key));
      this.#building.clear();
    }
  }

  /** The Mesh Keys of the bodies of `full` still to build, by component. */
  #missing(full: ProjectState): Map<string, string[]> {
    const missing = new Map<string, string[]>();
    for (const { entityId, meshKey } of meshesOf(full)) {
      if (!this.#bodies.has(meshKey) && !this.#building.has(meshKey)) {
        missing.set(entityId, [...(missing.get(entityId) ?? []), meshKey]);
      }
    }
    return missing;
  }

  /** `full` with what of it is drawn, and what is pending. */
  #drawnOf(full: ProjectState): ProjectState {
    const placed = placedScenes(full);
    const plans = placed
      .filter(({ place, scene }) => this.#plans.get(placeName(place)) !== planOf(scene))
      .map(({ place }) => place);
    const pending: PendingScenes = {
      plans,
      model: meshesOf(full).some(({ meshKey }) => !this.#bodies.has(meshKey)),
      bodies: this.#missing(full).size,
    };
    if (plans.length === 0 && !pending.model) {
      return full;
    }
    const missing = new Set(plans.map(placeName));
    const built = <Scene extends Pick<StoreyScene, "meshes">>(scene: Scene): Scene => ({
      ...scene,
      meshes: scene.meshes.filter(({ meshKey }) => this.#bodies.has(meshKey)),
    });
    const drawn = (kind: ScenePlace["kind"], id: string, scene: StoreyScene): StoreyScene =>
      missing.has(placeName({ kind, id })) ? withoutPlan(scene) : built(scene);
    return {
      ...full,
      scenes: full.scenes.map((scene) => drawn("storey", scene.storeyId, scene)),
      ...(full.viewScenes === undefined
        ? {}
        : {
            viewScenes: full.viewScenes.map(({ viewId, scene, sceneBelow }) => ({
              viewId,
              scene: drawn("view", viewId, scene),
              ...(sceneBelow == null
                ? {}
                : { sceneBelow: drawn("belowView", viewId, sceneBelow) }),
            })),
          }),
      ...(full.scenesBelow === undefined
        ? {}
        : {
            scenesBelow: full.scenesBelow.map(({ storeyId, scene }) => ({
              storeyId,
              scene: drawn("belowStorey", storeyId, scene),
            })),
          }),
      allStoreysScene: built(full.allStoreysScene),
      pending,
    };
  }
}

/** Every mesh in `state`, one maybe several times. */
function meshesOf(state: ProjectState): { entityId: string; meshKey: string }[] {
  return [
    ...state.allStoreysScene.meshes,
    ...placedScenes(state).flatMap(({ scene }) => scene.meshes),
  ];
}

/** Names the floor plan of `scene` as it is drawn now, whatever its bodies. */
const planOf = (scene: StoreyScene): string => JSON.stringify({ ...scene, meshes: [] });

/** `scene` before its floor plan is drawn: its components, and nothing to draw. */
function withoutPlan({ appearances: _, ...scene }: StoreyScene): StoreyScene {
  return { ...scene, ...MOCK_EMPTY_PLAN, meshes: [], surfaces: [], planKeys: [] };
}
