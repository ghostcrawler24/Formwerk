import type { OpeningAnchor, SceneWall } from "../backend/BackendClient";
import type { ActionIcon, InfoboxField } from "../layout/contract";
import { pointBeside } from "../plan/WallPlan";
import type { PreviewShape } from "../viewport";
import type { OpeningSnapFound } from "./OpeningSnap";

/**
 * What the tool *Fenster* (`WindowTool.ts`, #331) and the tool *Tür* (`DoorTool.ts`, #335)
 * share (#302): the field „Ankerpunkt“ of the Infobox and the marker of a snap along the wall.
 */

/** The anchor points of the field „Ankerpunkt“, in its order, each a symbol button. */
const OPENING_ANCHORS: readonly {
  readonly value: OpeningAnchor;
  readonly label: string;
  readonly icon: ActionIcon;
}[] = [
  { value: "left", label: "Linke Kante", icon: "anchor-left" },
  { value: "center", label: "Mitte", icon: "anchor-center" },
  { value: "right", label: "Rechte Kante", icon: "anchor-right" },
];

/**
 * The field „Ankerpunkt“ `id` of the tool of a window or door: symbol buttons for the left
 * edge, the centre and the right edge, `anchor` chosen; a new one goes to `onChoose`, for the
 * session.
 */
export function anchorField(
  id: string,
  anchor: OpeningAnchor,
  onChoose: (anchor: OpeningAnchor) => void,
): InfoboxField {
  return {
    kind: "choice",
    id,
    label: "Ankerpunkt",
    value: anchor,
    options: OPENING_ANCHORS.map(({ value, label, icon }) => ({ value, label, icon })),
    onChoose: (value) => {
      const chosen = OPENING_ANCHORS.find((option) => option.value === value);
      if (chosen !== undefined) {
        onChoose(chosen.value);
      }
    },
  };
}

/** The marker of `snap` at its place along `wall`, on the axis. */
export function snapMarker(wall: SceneWall, snap: OpeningSnapFound): PreviewShape {
  const [x, y] = pointBeside(wall, snap.along, 0);
  return { kind: "snapMarker", snap: snap.kind, point: { x, y }, text: snap.text };
}
