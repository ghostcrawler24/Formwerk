import { useRef } from "react";

import type {
  Criterion,
  ObjectParameter,
  ParameterValue,
  SceneWall,
} from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import type { ChangeHandler } from "./Changes";
import type { Selection } from "./Selection";

/** What „Alle gleichen auswählen“ compares: the type, the Assembly or the Layer. */
export type Sameness = "type" | "assembly" | "layer";

/** The entries of „Alle gleichen auswählen“ in the context menu, in their order. */
export const SAMENESS_LABELS: readonly { readonly sameness: Sameness; readonly label: string }[] =
  [
    { sameness: "type", label: "Alle gleichen auswählen: gleicher Typ" },
    { sameness: "assembly", label: "Alle gleichen auswählen: gleicher Aufbau" },
    { sameness: "layer", label: "Alle gleichen auswählen: gleicher Layer" },
  ];

/**
 * „Alle gleichen auswählen“ (#142) in the floor plan of the Storey `storeyId`: selects the
 * components of that Storey that are like the component `entityId`, through „nach
 * Kriterien auswählen“ (`selectByCriteria`), which the core evaluates. The hits replace the
 * selection, only those `within` keeps (those that touch the Markierungsbereich, #162); it is
 * a normal selection, no change and no Undo Step. In the Saved View `savedViewId` only what that
 * shows is hit (#599).
 *
 * - *gleicher Typ*: `type is` its type (every component of the floor plan is a wall);
 * - *gleicher Aufbau*: `assembly is` its Assembly; for a wall with direct thickness the
 *   walls of the same thickness without an Assembly (`type is wall`, `assembly is null`,
 *   `thickness is` its thickness);
 * - *gleicher Layer*: `layer is` its Layer.
 *
 * The values of the component come from `objectParameters`. An error of the backend goes to
 * `handleChange` like that of a change, which shows its message; the selection then stays.
 * While the backend works on it, a second run sends nothing. Returns whether the component
 * can be compared (it is a wall of `walls`) and the run.
 */
export function useSelectSame({
  storeyId,
  savedViewId,
  walls,
  selection,
  within,
  handleChange,
}: {
  storeyId: string;
  savedViewId: string | null;
  walls: readonly SceneWall[];
  selection: Selection;
  within: (entityIds: readonly string[]) => readonly string[];
  handleChange: ChangeHandler;
}): {
  readonly comparable: (entityId: string) => boolean;
  readonly selectSame: (entityId: string, sameness: Sameness) => void;
} {
  const backend = useBackend();
  // While the backend works on it.
  const selecting = useRef(false);
  const comparable = (entityId: string) => walls.some((wall) => wall.entityId === entityId);

  async function select(entityId: string, sameness: Sameness): Promise<void> {
    selecting.current = true;
    try {
      let criteria: Criterion[] = [{ field: "type", operator: "is", value: "wall" }];
      if (sameness !== "type") {
        const parameters = await backend.objectParameters([entityId]);
        if (parameters.status === "error") {
          handleChange(parameters);
          return;
        }
        criteria = sameCriteria(sameness, parameters.data);
      }
      const hits = await backend.selectByCriteria(criteria, storeyId, savedViewId);
      if (hits.status === "error") {
        handleChange(hits);
        return;
      }
      selection.select(within(hits.data));
    } finally {
      selecting.current = false;
    }
  }

  return {
    comparable,
    selectSame: (entityId, sameness) => {
      if (selecting.current || !comparable(entityId)) {
        return;
      }
      void select(entityId, sameness);
    },
  };
}

/** The criteria of *gleicher Aufbau* or *gleicher Layer* for a wall with `parameters`. */
function sameCriteria(sameness: Sameness, parameters: readonly ObjectParameter[]): Criterion[] {
  const value = (key: string): ParameterValue | null =>
    parameters.find((parameter) => parameter.key === key)?.value ?? null;
  const reference = (key: string): string | null => {
    const id = value(key);
    return typeof id === "string" ? id : null;
  };
  if (sameness === "layer") {
    return [{ field: "layer", operator: "is", value: reference("layerRef") }];
  }
  if (value("structure") === "assembly") {
    return [{ field: "assembly", operator: "is", value: reference("assemblyRef") }];
  }
  const thickness = value("thickness");
  return [
    { field: "type", operator: "is", value: "wall" },
    { field: "assembly", operator: "is", value: null },
    { field: "thickness", operator: "is", value: typeof thickness === "number" ? thickness : null },
  ];
}
