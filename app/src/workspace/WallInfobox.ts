import type { ReferenceSide, SceneWall } from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import { useInfobox, type InfoboxField } from "../layout/contract";
import type { ChangeHandler } from "./Changes";
import type { Selection } from "./Selection";

/** The Reference Side as the infobox shows it. */
const REFERENCE_SIDE_NAMES: Readonly<Record<ReferenceSide, string>> = {
  left: "links",
  center: "Mitte",
  right: "rechts",
};

/**
 * The infobox of a view while the calling component is mounted: with exactly one component
 * selected and that one a wall of `walls`, its thickness („Dicke“, a change „Dicke ändern“
 * through `changeThickness`), its height („Höhe“, a change „Höhe ändern“ through
 * `changeHeight`) and its Reference Side („Bezugsseite“, switched on with
 * `switchReferenceSide`, the run of the action „Bezugsseite“); otherwise nothing. Before a
 * change it calls `onChange`, so an input begun on the selection stops; the answer of the
 * backend goes to `handleChange`.
 */
export function useWallInfobox({
  selection,
  walls,
  onChange,
  switchReferenceSide,
  handleChange,
}: {
  selection: Selection;
  walls: readonly SceneWall[];
  onChange: () => void;
  switchReferenceSide: () => void;
  handleChange: ChangeHandler;
}): void {
  const backend = useBackend();
  const [selectedId] = selection.ids.size === 1 ? selection.ids : [];
  const wall = walls.find((candidate) => candidate.entityId === selectedId);
  const fields: InfoboxField[] =
    wall === undefined
      ? []
      : [
          {
            kind: "length",
            id: "thickness",
            label: "Dicke",
            value: wall.thickness,
            onCommit: async (thickness) => {
              onChange();
              handleChange(await backend.changeThickness(wall.entityId, thickness));
            },
          },
          {
            kind: "length",
            id: "height",
            label: "Höhe",
            value: wall.height,
            onCommit: async (height) => {
              onChange();
              handleChange(await backend.changeHeight(wall.entityId, height));
            },
          },
          {
            kind: "cycle",
            id: "reference-side",
            label: "Bezugsseite",
            value: REFERENCE_SIDE_NAMES[wall.referenceSide],
            onNext: switchReferenceSide,
          },
        ];
  useInfobox(fields);
}
