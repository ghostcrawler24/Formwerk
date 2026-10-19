import { useRef } from "react";

import { useBackend } from "../backend/BackendContext";
import type { SceneWall } from "../backend/BackendClient";
import { useAction } from "../layout/contract";
import type { ChangeHandler } from "./Changes";
import type { Selection } from "./Selection";

/**
 * „Bezugsseite umschalten“ of the selected walls of a view, while the calling component is
 * mounted: the action „Bezugsseite“, greyed out while no wall of `walls` is selected. It
 * calls `switchReferenceSides` once with all selected walls, which go from `left` to
 * `center` to `right` and back to `left`, their bodies staying where they are; it is one
 * Undo Step. Selected components that are no walls stay out of it.
 *
 * It first calls `onSwitch`, so an input begun on the selection (the palette, a move)
 * stops. The answer of the backend goes to `handleChange`; the selection stays, as the walls
 * stay where they are. While the backend switches, a second click does not send the same
 * walls again.
 */
export function useReferenceSideAction({
  selection,
  walls,
  onSwitch,
  handleChange,
}: {
  selection: Selection;
  walls: readonly SceneWall[];
  onSwitch: () => void;
  handleChange: ChangeHandler;
}): void {
  const backend = useBackend();
  // While the backend switches.
  const switching = useRef(false);
  const selectedWalls = walls
    .map((wall) => wall.entityId)
    .filter((entityId) => selection.ids.has(entityId));

  async function switchReferenceSides(wallIds: string[]): Promise<void> {
    switching.current = true;
    try {
      handleChange(await backend.switchReferenceSides(wallIds));
    } finally {
      switching.current = false;
    }
  }

  useAction({
    id: "reference-side",
    label: "Bezugsseite",
    title: "Bezugsseite: links, Mitte, rechts",
    disabled: selectedWalls.length === 0,
    run: () => {
      if (selectedWalls.length === 0 || switching.current) {
        return;
      }
      onSwitch();
      void switchReferenceSides(selectedWalls);
    },
  });
}
