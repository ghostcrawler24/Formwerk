import { showLater, takeUnshown, type SentCommand } from "../profile";
import type {
  FoundMeshes,
  MeshGeometry,
  PlanGeometry,
  ProjectState,
  SceneMesh,
  ScenePlanKey,
} from "./BackendClient";

/** How many bytes of geometry the store holds at most, unless the state shown needs more. */
export const MESH_LIMIT_BYTES = 512 * 1024 * 1024;

/** What the user reads when the geometry of a state cannot be fetched, before the reason. */
const NOT_DRAWN = "Der neue Stand des Modells lässt sich nicht zeichnen.";
/** The same for a view beside the project, e.g. a comparison ({@link MeshStore.load}). */
const VIEW_NOT_DRAWN = "Eine Ansicht lässt sich nicht zeichnen.";

/** Meshes that stay in the store for what a view shows beside the project ({@link MeshStore.load}). */
export interface MeshHold {
  /** The view does not show them any more; a second time it does nothing. */
  release(): void;
}

/** A mesh or a floor plan the store holds, and how many bytes its numbers take. */
interface Held {
  readonly mesh?: MeshGeometry;
  readonly plan?: PlanGeometry;
  readonly bytes: number;
}

/** The newest state that came, and what became of its meshes. */
interface Arrival {
  readonly state: ProjectState;
  /** The keys of the meshes and floor plans of all its scenes. */
  readonly keys: ReadonlySet<string>;
  /** The commands on their way to a view with this state, for the profile (#616). */
  readonly commands: SentCommand[];
  /** Settles once all its meshes are there, cannot be had, or a newer state came; never rejects. */
  settled: Promise<void>;
}

/**
 * The geometry of the display meshes by their Mesh Keys (#620), outside of React. It takes every
 * new state of the project ({@link ready}), fetches in one call the meshes it does not hold yet,
 * and lets the state go on only when all are there, so that no view ever shows half of it. What the
 * core has not drawn yet (`ProjectState.pending`, #667) is not in the state and holds up nothing: it
 * comes with a later one.
 *
 * - A newer state replaces one whose meshes are still on their way: the older one never goes on.
 * - If the meshes cannot be fetched, {@link onFailure} says so; if the backend does not know one
 *   either, a newer state is on its way. Both leave the state without its meshes
 *   ({@link holds} says no), so the last good picture stays, and the next state asks again.
 *
 * A view that shows something else than the state of the project (a comparison, another branch,
 * the sides of a merge, the preview of the AI) asks for its meshes with {@link load} and holds
 * them as long as it shows them (#622).
 *
 * The triangles of the floor plans (#662) are the same to it as meshes, under the
 * Plan-Geometrie-Schlüssel of their components: wherever it says mesh, they are meant too.
 *
 * It holds the meshes of the state shown and of these views, and those no longer used up to a
 * limit for all, the longest unused given back first.
 */
export class MeshStore {
  readonly #fetchMeshes: (keys: readonly string[]) => Promise<FoundMeshes>;
  readonly #limit: number;
  /** The meshes; those not in use in the order in which they went out of use. */
  readonly #meshes = new Map<string, Held>();
  /** The bytes of {@link #meshes} together. */
  #bytes = 0;
  /** The call each mesh on its way comes with. */
  readonly #onTheWay = new Map<string, Promise<void>>();
  /** The last state with all its meshes; `null` without an open project. */
  #shown: { readonly folder: string; readonly keys: ReadonlySet<string> } | null = null;
  #newest: Arrival | null = null;
  /** The Mesh Keys the views beside the project show or wait for ({@link load}). */
  readonly #holds = new Set<ReadonlySet<string>>();
  readonly #failureListeners = new Set<(message: string) => void>();

  constructor(
    fetchMeshes: (keys: readonly string[]) => Promise<FoundMeshes>,
    limit: number = MESH_LIMIT_BYTES,
  ) {
    this.#fetchMeshes = fetchMeshes;
    this.#limit = limit;
  }

  /**
   * The geometry of the mesh `meshKey`, always there for a state that {@link holds}. Bound to the
   * store, to hand it on as it is.
   */
  readonly geometry = (meshKey: string): MeshGeometry | undefined =>
    this.#meshes.get(meshKey)?.mesh;

  /**
   * The triangles of the floor plan of the component whose `ScenePlanKey` has `geometryKey`, always
   * there for a state that {@link holds}: its n-th fill is that of the n-th of the component's
   * `cutPolygons` in the scene, its n-th outline that of the n-th of its `outlines`
   * (`trianglesOfPolygon` in `MeshBytes.ts`). Bound like {@link geometry}.
   */
  readonly planGeometry = (geometryKey: string): PlanGeometry | undefined =>
    this.#meshes.get(geometryKey)?.plan;

  /** Whether every mesh of `state` is there, so that a view can show it. */
  holds(state: ProjectState): boolean {
    return [...keysOf(state)].every((key) => this.#meshes.has(key));
  }

  /**
   * Takes the new state `state` and answers once it is settled what to show: `state`, or the
   * newer one that came meanwhile. Whether its meshes are there says {@link holds}.
   */
  async ready(state: ProjectState): Promise<ProjectState> {
    // The commands of a state replaced on its way reach the views with this one.
    const commands = [...(this.#newest?.commands.splice(0) ?? []), ...takeUnshown()];
    let arrival: Arrival = {
      state,
      keys: keysOf(state),
      commands,
      settled: Promise.resolve(),
    };
    this.#newest = arrival;
    arrival.settled = this.#settle(arrival);
    for (;;) {
      await arrival.settled;
      if (this.#newest === null || this.#newest === arrival) {
        return arrival.state;
      }
      arrival = this.#newest;
    }
  }

  /**
   * Fetches in one call the meshes `keysShown` that are not there yet, for a view that shows
   * something beside the state of the project. Once all are there it answers with the hold that
   * keeps them until the view releases it; `null` if they cannot be had, which
   * {@link onFailure} tells, or, without a word, once the view does not want them any more
   * (`wanted`), as it shows something newer.
   */
  async load(
    keysShown: Iterable<string>,
    wanted: () => boolean = () => true,
  ): Promise<MeshHold | null> {
    const keys: ReadonlySet<string> = new Set(keysShown);
    this.#holds.add(keys);
    let failure = "";
    try {
      if (await this.#load(keys, () => wanted() && this.#holds.has(keys))) {
        return { release: () => this.#letGo(keys) };
      }
    } catch (error) {
      failure = messageOf(error);
    }
    // After the project was closed, nobody waits for them any more.
    if (this.#holds.has(keys)) {
      this.#letGo(keys);
      if (wanted()) {
        this.#tell(VIEW_NOT_DRAWN, failure);
      }
    }
    return null;
  }

  /** The project was closed: none of its meshes is in use any more, in no view. */
  release(): void {
    const keys = [this.#shown?.keys ?? [], ...this.#holds].flatMap((held) => [...held]);
    this.#shown = null;
    this.#newest = null;
    this.#holds.clear();
    this.#retire(keys);
    this.#giveBack();
  }

  /**
   * Calls `listener` with the message for the user whenever the newest state, or what a view shows
   * beside it, cannot be drawn; the result stops it.
   */
  onFailure(listener: (message: string) => void): () => void {
    this.#failureListeners.add(listener);
    return () => void this.#failureListeners.delete(listener);
  }

  async #settle(arrival: Arrival): Promise<void> {
    let failure: string | null = null;
    let complete = false;
    try {
      complete = await this.#load(arrival.keys, () => this.#newest === arrival);
    } catch (error) {
      failure = messageOf(error);
    }
    if (this.#newest !== arrival) {
      return;
    }
    const commands = arrival.commands.splice(0);
    const { folder } = arrival.state;
    if (complete) {
      const before = this.#shown?.keys ?? [];
      this.#shown = { folder, keys: arrival.keys };
      this.#retire(before);
      showLater(commands);
    } else if (failure !== null || this.#shown?.folder !== folder) {
      // Without a picture of the project there is nothing that could stay.
      this.#tell(NOT_DRAWN, failure ?? "");
    }
  }

  /** Tells the user `what`, and `reason` if there is one. */
  #tell(what: string, reason: string): void {
    const message = [what, reason].filter(Boolean).join(" ");
    this.#failureListeners.forEach((listener) => listener(message));
  }

  /**
   * Fetches the meshes `keys` that are not there; whether all are there afterwards. It asks for
   * each once at most, and not for one that is already on its way for another state or view,
   * unless that call brought it not. It gives up once they are no longer `wanted`.
   */
  async #load(keys: ReadonlySet<string>, wanted: () => boolean): Promise<boolean> {
    const asked = new Set<string>();
    for (;;) {
      const missing = [...keys].filter((key) => !this.#meshes.has(key));
      if (missing.length === 0) {
        return true;
      }
      if (!wanted() || missing.some((key) => asked.has(key))) {
        return false;
      }
      const others = new Set(missing.flatMap((key) => this.#onTheWay.get(key) ?? []));
      const own = missing.filter((key) => !this.#onTheWay.has(key));
      own.forEach((key) => asked.add(key));
      await Promise.all([
        ...(own.length === 0 ? [] : [this.#fetch(own)]),
        // Whose state it is tells why it failed.
        ...[...others].map((call) => call.catch(() => {})),
      ]);
    }
  }

  /** Fetches the meshes `keys` in one call. */
  #fetch(keys: readonly string[]): Promise<void> {
    const call = this.#fetchMeshes(keys)
      .then(({ meshes, plans }) => {
        meshes.forEach((mesh, key) => this.#holdMesh(key, mesh));
        plans.forEach((plan, key) => this.#holdPlan(key, plan));
        this.#giveBack();
      })
      .finally(() => keys.forEach((key) => this.#onTheWay.delete(key)));
    keys.forEach((key) => this.#onTheWay.set(key, call));
    return call;
  }

  /**
   * Holds `mesh` with numbers of its own. As they come, they lie in the bytes of the whole answer,
   * so one wall still in use would keep all of a project in memory, and the limit would count what
   * giving a mesh back does not free.
   */
  #holdMesh(key: string, mesh: MeshGeometry): void {
    const geometry: MeshGeometry = {
      positions: mesh.positions.slice(),
      normals: mesh.normals.slice(),
      indices: mesh.indices.slice(),
      groups: mesh.groups,
      edges: mesh.edges.slice(),
    };
    const { positions, normals, indices, edges } = geometry;
    const bytes =
      positions.byteLength + normals.byteLength + indices.byteLength + edges.byteLength;
    this.#hold(key, { mesh: geometry, bytes });
  }

  /** Holds `plan` with numbers of its own, like a mesh. */
  #holdPlan(key: string, plan: PlanGeometry): void {
    const positions = plan.positions.slice();
    const indices = plan.indices.slice();
    this.#hold(key, {
      plan: { ...plan, positions, indices },
      bytes: positions.byteLength + indices.byteLength,
    });
  }

  #hold(key: string, held: Held): void {
    if (!this.#meshes.has(key)) {
      this.#meshes.set(key, held);
      this.#bytes += held.bytes;
    }
  }

  /** A view does not show the meshes `keys` it held any more. */
  #letGo(keys: ReadonlySet<string>): void {
    if (this.#holds.delete(keys)) {
      this.#retire(keys);
      this.#giveBack();
    }
  }

  /** Those of the meshes `keys`, in use until now, that nothing uses any more go out of use now. */
  #retire(keys: Iterable<string>): void {
    for (const key of keys) {
      const held = this.#meshes.get(key);
      if (held !== undefined && !this.#inUse(key)) {
        this.#meshes.delete(key);
        this.#meshes.set(key, held);
      }
    }
  }

  /** Whether the state shown, the newest one or a view beside them has the mesh `key`. */
  #inUse(key: string): boolean {
    return (
      this.#shown?.keys.has(key) === true ||
      this.#newest?.keys.has(key) === true ||
      [...this.#holds].some((held) => held.has(key))
    );
  }

  /** Gives back meshes out of use, the longest unused first, until the limit holds. */
  #giveBack(): void {
    if (this.#bytes <= this.#limit) {
      return;
    }
    for (const [key, { bytes }] of this.#meshes) {
      if (!this.#inUse(key)) {
        this.#meshes.delete(key);
        this.#bytes -= bytes;
        if (this.#bytes <= this.#limit) {
          return;
        }
      }
    }
  }
}

/**
 * The keys of the meshes and floor plans of every scene of `state`, each once. An open Saved View
 * and what shows through a floor plan may have others (#583, #591).
 */
function keysOf(state: ProjectState): ReadonlySet<string> {
  const { viewScenes = [], scenesBelow = [] } = state;
  const scenes = [
    ...state.scenes,
    ...viewScenes.map(({ scene }) => scene),
    ...viewScenes.flatMap(({ sceneBelow }) => sceneBelow ?? []),
    ...scenesBelow.map(({ scene }) => scene),
  ];
  return new Set([
    ...keysOfMeshes(state.allStoreysScene.meshes, ...scenes.map(({ meshes }) => meshes)),
    ...keysOfPlans(...scenes.map(({ planKeys }) => planKeys)),
  ]);
}

/** The Plan-Geometrie-Schlüssel in `lists`, each once; a scene may have none. */
export function keysOfPlans(
  ...lists: readonly (readonly ScenePlanKey[] | null | undefined)[]
): ReadonlySet<string> {
  return new Set(
    lists.flatMap((keys) => (keys ?? []).flatMap(({ geometryKey }) => geometryKey ?? [])),
  );
}

/** The Mesh Keys of the meshes in `lists`, each once. */
export function keysOfMeshes(...lists: readonly (readonly SceneMesh[])[]): ReadonlySet<string> {
  const keys = new Set<string>();
  for (const meshes of lists) {
    for (const { meshKey } of meshes) {
      keys.add(meshKey);
    }
  }
  return keys;
}

/** The text of `error`: Tauri rejects with a string, the reader of the bytes with an `Error`. */
function messageOf(error: unknown): string {
  return error instanceof Error ? error.message : typeof error === "string" ? error : "";
}
