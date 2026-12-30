import { showLater, takeUnshown, type SentCommand } from "../profile";
import type { FoundMeshes, MeshGeometry, ProjectState } from "./BackendClient";

/** How many bytes of geometry the store holds at most, unless the state shown needs more. */
export const MESH_LIMIT_BYTES = 512 * 1024 * 1024;

/** What the user reads when the geometry of a state cannot be fetched, before the reason. */
const NOT_DRAWN = "Der neue Stand des Modells lässt sich nicht zeichnen.";

/** A mesh the store holds, and how many bytes its numbers take. */
interface Held {
  readonly geometry: MeshGeometry;
  readonly bytes: number;
}

/** The newest state that came, and what became of its meshes. */
interface Arrival {
  readonly state: ProjectState;
  /** The Mesh Keys of all its scenes. */
  readonly keys: ReadonlySet<string>;
  /** The commands on their way to a view with this state, for the profile (#616). */
  readonly commands: SentCommand[];
  /** Settles once all its meshes are there, cannot be had, or a newer state came; never rejects. */
  settled: Promise<void>;
}

/**
 * The geometry of the display meshes by their Mesh Keys (#620), outside of React. It takes every
 * new state of the project ({@link ready}), fetches in one call the meshes it does not hold yet,
 * and lets the state go on only when all are there, so that no view ever shows half of it.
 *
 * - A newer state replaces one whose meshes are still on their way: the older one never goes on.
 * - If the meshes cannot be fetched, {@link onFailure} says so; if the backend does not know one
 *   either, a newer state is on its way. Both leave the state without its meshes
 *   ({@link holds} says no), so the last good picture stays, and the next state asks again.
 *
 * It holds the meshes of the state shown, and those no longer used up to a limit for all, the
 * longest unused given back first.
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
  readonly #failureListeners = new Set<(message: string) => void>();

  constructor(
    fetchMeshes: (keys: readonly string[]) => Promise<FoundMeshes>,
    limit: number = MESH_LIMIT_BYTES,
  ) {
    this.#fetchMeshes = fetchMeshes;
    this.#limit = limit;
  }

  /** The geometry of the mesh `meshKey`, always there for a state that {@link holds}. */
  geometry(meshKey: string): MeshGeometry | undefined {
    return this.#meshes.get(meshKey)?.geometry;
  }

  /** Whether every mesh of `state` is there, so that a view can show it. */
  holds(state: ProjectState): boolean {
    return [...meshKeysOf(state)].every((key) => this.#meshes.has(key));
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
      keys: meshKeysOf(state),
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

  /** The project was closed: none of its meshes is in use any more. */
  release(): void {
    this.#retire(new Set());
    this.#shown = null;
    this.#newest = null;
    this.#giveBack();
  }

  /**
   * Calls `listener` with the message for the user whenever the newest state cannot be shown;
   * the result stops it.
   */
  onFailure(listener: (message: string) => void): () => void {
    this.#failureListeners.add(listener);
    return () => void this.#failureListeners.delete(listener);
  }

  async #settle(arrival: Arrival): Promise<void> {
    let failure: string | null = null;
    let complete = false;
    try {
      complete = await this.#load(arrival);
    } catch (error) {
      failure = messageOf(error);
    }
    if (this.#newest !== arrival) {
      return;
    }
    const commands = arrival.commands.splice(0);
    const { folder } = arrival.state;
    if (complete) {
      this.#retire(arrival.keys);
      this.#shown = { folder, keys: arrival.keys };
      showLater(commands);
    } else if (failure !== null || this.#shown?.folder !== folder) {
      // Without a picture of the project there is nothing that could stay.
      const message = [NOT_DRAWN, failure].filter(Boolean).join(" ");
      this.#failureListeners.forEach((listener) => listener(message));
    }
  }

  /**
   * Fetches the meshes of `arrival` that are not there; whether all are there afterwards. It asks
   * for each once at most, and not for one that is already on its way for another state, unless
   * that call brought it not.
   */
  async #load(arrival: Arrival): Promise<boolean> {
    const asked = new Set<string>();
    for (;;) {
      const missing = [...arrival.keys].filter((key) => !this.#meshes.has(key));
      if (missing.length === 0) {
        return true;
      }
      if (this.#newest !== arrival || missing.some((key) => asked.has(key))) {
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
      .then(({ meshes }) => {
        meshes.forEach((geometry, key) => this.#hold(key, geometry));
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
  #hold(key: string, mesh: MeshGeometry): void {
    if (this.#meshes.has(key)) {
      return;
    }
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
    this.#meshes.set(key, { geometry, bytes });
    this.#bytes += bytes;
  }

  /** The meshes of the state shown that are not among `next` go out of use now. */
  #retire(next: ReadonlySet<string>): void {
    for (const key of this.#shown?.keys ?? []) {
      const held = this.#meshes.get(key);
      if (held !== undefined && !next.has(key)) {
        this.#meshes.delete(key);
        this.#meshes.set(key, held);
      }
    }
  }

  /** Gives back meshes out of use, the longest unused first, until the limit holds. */
  #giveBack(): void {
    if (this.#bytes <= this.#limit) {
      return;
    }
    for (const [key, { bytes }] of this.#meshes) {
      if (this.#shown?.keys.has(key) !== true && this.#newest?.keys.has(key) !== true) {
        this.#meshes.delete(key);
        this.#bytes -= bytes;
        if (this.#bytes <= this.#limit) {
          return;
        }
      }
    }
  }
}

/** The Mesh Keys of every scene of `state`, each once. */
function meshKeysOf(state: ProjectState): ReadonlySet<string> {
  const keys = new Set<string>();
  for (const { meshes } of [state.allStoreysScene, ...state.scenes]) {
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
