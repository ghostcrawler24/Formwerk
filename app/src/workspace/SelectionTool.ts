import { useAction, type ActionIcon } from "../layout/contract";
import { actedHotspot } from "./HotspotActions";
import { useMarquee } from "./Marquee";
import { SELECTION_METHOD, SELECTION_METHODS, type SelectionMethod } from "./Selection";
import { useSessionSetting } from "./SessionSettings";
import { useStepThrough } from "./StepThrough";
import type { ToolContext, ToolDescription, ToolInstance } from "./ToolRegistry";
import { useTrim } from "./Trim";

/**
 * The tool „Auswahl“ of the Tool Registry, on at the start: a click or a rectangle selects
 * (see `useSelection`), by the Auswahlmethode of the button in the topbar, which holds for the
 * session ({@link SELECTION_METHOD}, see {@link useSelectionMethodAction}). The Edit Actions of the selection start under
 * it (see `useTools`): like in ArchiCAD, a click without Shift on a selected component starts
 * the first action of the hotspot it hits directly, unless it is not possible there (see
 * {@link actedHotspot}), and opens the Pet Palette; while one is on, its clicks are its points
 * and a drag selects nothing. On the window or door of the one promoted detail selected, the Pet
 * Palette is that of the detail (#647).
 *
 * Without an Edit Action and „Benutzerursprung setzen“, Tab highlights the next of the
 * components under the pointer, which the next click selects instead of starting an action
 * (see {@link useStepThrough}); Strg+Klick on a wall is „Stutzen“ (see {@link useTrim});
 * Alt+Klick on a wall the Pipette and Strg+Alt+Klick the Spritze, before „Stutzen“ (see
 * `useEyedropper`). A double click replaces an action the two clicks before may have started
 * with the settings of the component, together with the selection it is in; a component on a
 * locked Layer (#171) gets none.
 *
 * Escape takes back, in this order: the kept points of the track, an Edit Action, the
 * component Tab highlighted, the selection, last the Markierungsbereich of the floor plan.
 */
export const SELECTION_TOOL = {
  id: "selection",
  action: { id: "selection-tool", label: "Auswahl", title: "Auswahl (Q)", icon: "select" },
  shortcut: "Q",
  editsSelection: true,
  use: useSelectionInstance,
} as const satisfies ToolDescription;

function useSelectionInstance({
  storeyId,
  scene,
  handleChange,
  selection,
  active,
  settingOrigin,
  edits,
  details,
  eyedropper,
  hovered,
  clearTrack,
  openSettings,
}: ToolContext): ToolInstance {
  const [marquee, setMarquee] = useMarquee(storeyId);
  const { editing } = edits;
  // Tab and „Stutzen“ while „Auswahl“ takes the clicks itself.
  const free = active && editing === undefined && !settingOrigin;
  const stepThrough = useStepThrough({ active: free });
  const trim = useTrim({
    active: free,
    walls: scene.walls,
    handleChange,
    onParts: selection.selectNew,
  });
  const removeMarquee = () => {
    if (marquee === null) {
      return false;
    }
    setMarquee(null);
    return true;
  };

  return {
    active,
    preview:
      editing?.preview ??
      (trim.preview.length > 0
        ? trim.preview
        : stepThrough.stepped === null
          ? selection.preview
          : stepThrough.preview),
    hint: editing?.hint ?? trim.hint ?? stepThrough.hint ?? selection.hint,
    live: editing?.live ?? null,
    field: editing?.field ?? null,
    infobox: [],
    // What a click would do on the component under the pointer (#199).
    pointerTool: active && editing === undefined ? eyedropper.actionFor(hovered) : null,
    onPointer: (pointer) => {
      edits.onPointer(pointer);
      trim.onPointer(pointer);
    },
    onPick: (entityId, pointer, hotspots) => {
      if (editing !== undefined) {
        return;
      }
      // Pipette and Spritze (Alt, Strg+Alt) before „Stutzen“ (Strg alone).
      if (eyedropper.onPick(entityId, pointer) || trim.pick(entityId, pointer)) {
        return;
      }
      // The component Tab highlighted is what the click takes, without a hotspot action.
      if (stepThrough.stepped !== null) {
        selection.click(stepThrough.stepped, pointer.shift);
        stepThrough.clear();
        return;
      }
      const hotspot = pointer.shift ? null : actedHotspot(hotspots, selection.ids, details);
      if (hotspot === null) {
        selection.click(entityId, pointer.shift);
      } else {
        edits.startAt(pointer, hotspot);
      }
    },
    onDoublePick: (entityId) => {
      if (entityId === null) {
        return;
      }
      edits.cancel();
      if (selection.ids.has(entityId)) {
        openSettings([...selection.ids]);
      } else if (selection.selectable([entityId]).length > 0) {
        // A component on a locked Layer (#171) gets no settings.
        selection.click(entityId, false);
        openSettings([entityId]);
      }
    },
    onDrag: (drag) => {
      if (editing === undefined) {
        selection.drag(drag);
      }
    },
    // Tab steps through the components a click may select, none on a locked Layer (#171).
    onHover: (entityIds) => stepThrough.onHover(selection.selectable(entityIds)),
    escape: () =>
      clearTrack() || edits.cancel() || stepThrough.clear() || selection.clear() || removeMarquee(),
    cancel: edits.cancel,
  };
}

/**
 * The button „Auswahlmethode“ in the topbar (#430) while the calling component is mounted: its
 * symbol and name show the Auswahlmethode of the session ({@link SELECTION_METHOD}), e.g.
 * „Auswahlmethode: berührt“ with a dashed rectangle, and a click switches to the other one.
 */
export function useSelectionMethodAction(): void {
  const [method, setMethod] = useSessionSetting(SELECTION_METHOD);
  const shown = SELECTION_METHODS.find(({ value }) => value === method) ?? SELECTION_METHODS[0];
  const other = SELECTION_METHODS.find(({ value }) => value !== method) ?? SELECTION_METHODS[0];
  const label = `Auswahlmethode: ${shown.label}`;
  useAction({
    id: "selection-method",
    label,
    title: label,
    icon: SELECTION_METHOD_ICONS[shown.value],
    run: () => setMethod(other.value),
  });
}

/** The symbol of each Auswahlmethode, like the rectangle of „Auswahl“ in the plan. */
const SELECTION_METHOD_ICONS: Readonly<Record<SelectionMethod, ActionIcon>> = {
  touched: "selection-touched",
  contained: "selection-contained",
};
