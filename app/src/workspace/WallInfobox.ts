import type { ReferenceSide, SceneWall } from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import { useInfobox, type InfoboxField } from "../layout/contract";
import type { ChangeHandler } from "./Changes";
import type { Selection } from "./Selection";
import type { WallTool } from "./WallTool";

/** The Reference Side as the infobox shows it. */
const REFERENCE_SIDE_NAMES: Readonly<Record<ReferenceSide, string>> = {
  left: "links",
  center: "Mitte",
  right: "rechts",
};

/** The Reference Side after `side`, as „Bezugsseite“ switches it: links → Mitte → rechts. */
const NEXT_REFERENCE_SIDE: Readonly<Record<ReferenceSide, ReferenceSide>> = {
  left: "center",
  center: "right",
  right: "left",
};

/**
 * The infobox of a view while the calling component is mounted. With `wallTool` (while the
 * tool „Wand“ is on), the values of the next wall it draws: thickness („Dicke“), height
 * („Höhe“) and Reference Side („Bezugsseite“); changing them changes only the tool, not the
 * project, and is no Undo Step. Otherwise, with exactly one component selected and that one
 * a wall of `walls`, its thickness (a change „Dicke ändern“ through `changeThickness`), its
 * height (a change „Höhe ändern“ through `changeHeight`) and its Reference Side (switched
 * on with `switchReferenceSide`, the run of the action „Bezugsseite“); otherwise nothing.
 * Before a change of a wall it calls `onChange`, so an input begun on the selection stops;
 * the answer of the backend goes to `handleChange`.
 */
export function useWallInfobox({
  selection,
  walls,
  wallTool,
  onChange,
  switchReferenceSide,
  handleChange,
}: {
  selection: Selection;
  walls: readonly SceneWall[];
  wallTool: Pick<WallTool, "nextWall" | "changeNextWall"> | null;
  onChange: () => void;
  switchReferenceSide: () => void;
  handleChange: ChangeHandler;
}): void {
  const backend = useBackend();
  const [selectedId] = selection.ids.size === 1 ? selection.ids : [];
  const wall = walls.find((candidate) => candidate.entityId === selectedId);
  let fields: InfoboxField[] = [];
  if (wallTool !== null) {
    const { nextWall, changeNextWall } = wallTool;
    fields = wallFields(nextWall, {
      thickness: (thickness) => changeNextWall({ thickness }),
      height: (height) => changeNextWall({ height }),
      referenceSide: () =>
        changeNextWall({ referenceSide: NEXT_REFERENCE_SIDE[nextWall.referenceSide] }),
    });
  } else if (wall !== undefined) {
    fields = wallFields(wall, {
      thickness: async (thickness) => {
        onChange();
        handleChange(await backend.changeThickness(wall.entityId, thickness));
      },
      height: async (height) => {
        onChange();
        handleChange(await backend.changeHeight(wall.entityId, height));
      },
      referenceSide: switchReferenceSide,
    });
  }
  useInfobox(fields);
}

/** The values of a wall the infobox shows, of a wall drawn or of the next one. */
interface WallValues {
  readonly thickness: number;
  readonly height: number;
  readonly referenceSide: ReferenceSide;
}

/**
 * The fields of the infobox for a wall with `values`, in their order: „Dicke“, „Höhe“ and
 * „Bezugsseite“; what changing each does is up to `change`.
 */
function wallFields(
  values: WallValues,
  change: {
    thickness: (thickness: number) => void | Promise<void>;
    height: (height: number) => void | Promise<void>;
    referenceSide: () => void;
  },
): InfoboxField[] {
  return [
    { kind: "length", id: "thickness", label: "Dicke", value: values.thickness, onCommit: change.thickness },
    { kind: "length", id: "height", label: "Höhe", value: values.height, onCommit: change.height },
    {
      kind: "cycle",
      id: "reference-side",
      label: "Bezugsseite",
      value: REFERENCE_SIDE_NAMES[values.referenceSide],
      onNext: change.referenceSide,
    },
  ];
}
