import type {
  BackendClient,
  CadAttributeList,
  ErrorMessage,
  ObjectParameter,
  ParameterDefinition,
  Result,
  SceneMesh,
  StoreyScene,
} from "../backend/BackendClient";
import { componentOf } from "./ComponentKinds";
import type { ComponentListLoader } from "./ComponentListSource";

/**
 * Where the settings dialog reads components from: the open project ({@link projectSource}) or
 * another Model Branch ({@link branchSource}). It asks only its source, never which it is.
 */
export interface SettingsSource extends PartSource {
  /** The slabs, windows and doors of the scenes that show the components, none on an error. */
  readonly scenes: () => Promise<readonly SettingsScene[]>;
}

/** What of a {@link SettingsSource} the settings of a promoted detail need (#648). */
export interface PartSource {
  /** The Model Branch it only looks at, which stands above the fields; `null` if they can be changed. */
  readonly readOnly: string | null;
  /**
   * The Component Kind of each of `entityIds`, as the core names it, e.g. `wall` or
   * `genericObject`; `null` where the source does not say.
   */
  readonly kinds: (
    entityIds: readonly string[],
  ) => Promise<Result<(string | null)[], ErrorMessage>>;
  /** The parameter list of `tool`, with the CAD Attributes and Storeys there as options. */
  readonly parameterList: (tool: string) => Promise<Result<ParameterDefinition[], ErrorMessage>>;
  /** The values of the components `entityIds`, merged. */
  readonly values: (
    entityIds: readonly string[],
  ) => Promise<Result<ObjectParameter[], ErrorMessage>>;
  /** The window or door the promoted detail `entityId` sits in; `null` for any other component. */
  readonly hostOf: (entityId: string) => Promise<string | null>;
  /** The CAD Attributes there. */
  readonly attributes: () => Promise<Result<CadAttributeList[], ErrorMessage>>;
}

/** The meshes that tell the promoted details of a scene (`SceneMesh.parts`). */
export type MeshesOfParts = readonly Pick<SceneMesh, "entityId" | "parts">[];

/** What the settings dialog reads of a scene. */
export type SettingsScene = Pick<StoreyScene, "slabs" | "openings">;

/** The Model Branch whose components the settings dialog shows only to look at (#472). */
export interface SettingsBranch {
  readonly name: string;
  /** The floor plan of the branch that shows the components (`branchScene`). */
  readonly scene: StoreyScene;
}

/** The open project of `backend`; the kinds are those of its Bauteil-Liste, from `loadComponents`. */
export function projectSource(
  backend: BackendClient,
  loadComponents: ComponentListLoader,
): SettingsSource {
  return {
    readOnly: null,
    kinds: async (entityIds) => {
      const components = await loadComponents();
      if (components.status === "error") {
        return components;
      }
      const kindOf = new Map(components.data.map(({ id, objectType }) => [id, objectType]));
      return { status: "ok", data: entityIds.map((id) => kindOf.get(id) ?? null) };
    },
    parameterList: (tool) => backend.parameterList(tool),
    values: (entityIds) => backend.objectParameters([...entityIds]),
    hostOf: async (entityId) => {
      const components = await loadComponents();
      const entry =
        components.status === "ok" ? components.data.find(({ id }) => id === entityId) : undefined;
      return entry?.objectType === "part" ? (entry.hostId ?? null) : null;
    },
    attributes: () => backend.cadAttributes(),
    scenes: async () => {
      const state = await backend.projectState();
      if (state.status === "error") {
        return [];
      }
      // Those only 3D shows too, since an Override-Regel hides them in the plan (#590).
      const { planHiddenSlabs: slabs, planHiddenOpenings: openings } = state.data.allStoreysScene;
      // And those of the open Saved Views: one shows what lies on a Layer hidden elsewhere (#599).
      const ofViews = (state.data.viewScenes ?? []).map(({ scene }) => scene);
      return [...state.data.scenes, { slabs, openings }, ...ofViews];
    },
  };
}

/**
 * `branch` as of its last commit, also with components only it has; the kinds are those its
 * floor plan shows, those of promoted details by its meshes, since the Bauteil-Liste has only the
 * components of the open project.
 */
export function branchSource(backend: BackendClient, branch: SettingsBranch): SettingsSource {
  const { meshes } = branch.scene;
  return {
    ...branchPartSource(backend, branch.name, meshes),
    kinds: (entityIds) =>
      Promise.resolve({
        status: "ok",
        data: entityIds.map(
          (id) => componentOf(branch.scene, id)?.kind ?? (hostIn(meshes, id) ? "part" : null),
        ),
      }),
    scenes: () => Promise.resolve([branch.scene]),
  };
}

/** The promoted details `meshes` of the Model Branch `branch` show, as of its last commit. */
export function branchPartSource(
  backend: BackendClient,
  branch: string,
  meshes: MeshesOfParts,
): PartSource {
  return {
    readOnly: branch,
    kinds: (entityIds) =>
      Promise.resolve({
        status: "ok",
        data: entityIds.map((id) => (hostIn(meshes, id) === null ? null : "part")),
      }),
    parameterList: (tool) => backend.branchParameterList(branch, tool),
    values: (entityIds) => backend.branchObjectParameters(branch, [...entityIds]),
    hostOf: (entityId) => Promise.resolve(hostIn(meshes, entityId)),
    attributes: () => backend.branchCadAttributes(branch),
  };
}

/** The component of `meshes` that has the promoted detail `partId`; `null` for no such detail. */
function hostIn(meshes: MeshesOfParts, partId: string): string | null {
  const host = meshes.find((mesh) => mesh.parts?.some(({ entityId }) => entityId === partId));
  return host?.entityId ?? null;
}
