import { useLayoutEffect, useRef } from "react";

import type { ViewportPointer } from "../viewport";
import { doneAtOnce } from "./ChangeAction";
import type { EditActionContext, EditActionDescription, EditActionInstance } from "./EditActions";
import { useMultiplyDialog } from "./MultiplyDialog";

/**
 * The Edit Action „Multiplizieren“ (Strg+U) on the selection of a floor plan, from the Pet
 * Palette on the body or its key: it opens the dialog „Multiplizieren“ (see
 * {@link useMultiplyDialog}), whose OK lays out a row in the Edit Action of its action (see
 * {@link EditActionDescription.multiply}).
 */
export const MULTIPLY_ACTION: EditActionDescription = {
  id: "multiply",
  name: "Multiplizieren",
  icon: "multiply",
  shortcut: "Ctrl+U",
  kinds: ["wall", "slab", "stair"],
  hotspots: ["body"],
  use: useMultiplyAction,
};

/**
 * „Multiplizieren“ on the selection of a floor plan: its start, from the Pet Palette with the
 * click on the body or from Strg+U without one, first calls `before`, so an input begun stops,
 * then opens the dialog „Multiplizieren“, which it registers, for what OK starts. OK starts
 * the row through `startRow` with the components selected at the start and that click
 * (`null` for Strg+U) as its first point, with the `startRow` of the latest render. It is never on itself: the row is an Edit Action of its action.
 */
function useMultiplyAction({
  selection,
  before,
  startRow,
  multiplyActions,
}: EditActionContext): EditActionInstance {
  const openDialog = useMultiplyDialog();
  const latestStartRow = useRef(startRow);
  useLayoutEffect(() => {
    latestStartRow.current = startRow;
  });
  const open = (from: ViewportPointer | null) => {
    const entityIds = [...selection.ids];
    before();
    openDialog({
      start: (multiplication) => latestStartRow.current(multiplication, entityIds, from),
      actions: multiplyActions,
    });
  };
  return doneAtOnce((from) => open(from?.pointer ?? null));
}
