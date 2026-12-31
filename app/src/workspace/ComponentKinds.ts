import type { SceneOpening, SceneSlab, SceneStair, SceneWall } from "../backend/BackendClient";

/**
 * The Component Kinds (Bauteilarten) a tool of the Tool Registry draws, by the name the core
 * has for them (`objectType`, `parameterList`); a kind that no tool draws, e.g. the Freiform
 * (`freeform`), is none of them. A new kind with a tool adds its name here, and where
 * scenes have its components in {@link componentOf}.
 */
export type DrawnKind = "wall" | "slab" | SceneOpening["kind"] | "stair";

/**
 * The Component Kinds no tool draws, by the name the core has for them: Freiform and Objekt,
 * which may stand alone or sit in another component (#642, ADR 0022).
 */
export type UndrawnKind = "freeform" | "genericObject";

/**
 * The Component Kind of a promoted detail of a window or door (`part`, #647): no tool draws it
 * either, but it always sits in its opening.
 */
export type DetailKind = "part";

/** Whether `kind`, the `objectType` of a component, is one no tool draws. */
export function isUndrawnKind(kind: string): kind is UndrawnKind {
  return kind === "freeform" || kind === "genericObject";
}

/** Whether `kind` is an opening of a wall, whose Edit Actions are its own (#337). */
export function isOpeningKind(kind: DrawnKind | UndrawnKind | DetailKind): kind is SceneOpening["kind"] {
  return kind === "window" || kind === "door";
}

/** A component as a scene has it, with its kind. */
export type SceneComponent =
  | { readonly kind: "wall"; readonly component: SceneWall }
  | { readonly kind: "slab"; readonly component: SceneSlab }
  | { readonly kind: SceneOpening["kind"]; readonly component: SceneOpening }
  | { readonly kind: "stair"; readonly component: SceneStair };

/** The parts of a scene that name the kind of a component. */
export interface KindScene {
  readonly walls: readonly SceneWall[];
  readonly slabs?: readonly SceneSlab[] | null;
  readonly openings?: readonly SceneOpening[] | null;
  readonly stairs?: readonly SceneStair[] | null;
}

/**
 * The component `entityId` of `scene` with its kind; `null` if the scene has none, e.g. for a
 * component of which it has only the mesh, as of every kind no tool draws.
 */
export function componentOf(
  scene: KindScene,
  entityId: string | null | undefined,
): SceneComponent | null {
  const of = <Part extends { entityId: string }>(parts: readonly Part[] | null | undefined) =>
    parts?.find((part) => part.entityId === entityId);
  const wall = of(scene.walls);
  if (wall !== undefined) {
    return { kind: "wall", component: wall };
  }
  const slab = of(scene.slabs);
  if (slab !== undefined) {
    return { kind: "slab", component: slab };
  }
  const opening = of(scene.openings);
  if (opening !== undefined) {
    return { kind: opening.kind, component: opening };
  }
  const stair = of(scene.stairs);
  return stair === undefined ? null : { kind: "stair", component: stair };
}
