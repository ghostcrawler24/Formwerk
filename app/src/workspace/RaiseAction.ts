import { useState } from "react";

import { useBackend } from "../backend/BackendContext";
import type { PreviewShape, ViewportPointer } from "../viewport";
import type { EditActionContext, EditActionDescription, EditActionInstance } from "./EditActions";
import { useMultiplying, type Multiplication, type StartRow } from "./Multiplying";
import { EMPTY_TEXTS, type PointerField, type TrackerField } from "./PointerField";
import { endTransformation } from "./Transforming";
import { parseLength, useUnits } from "./Units";

/**
 * The Edit Action „Erhöhen“, on the body of the selection (see {@link useRaiseAction}); it
 * lays out the rows of „Multiplizieren“ with Erhöhen.
 */
export const RAISE_ACTION: EditActionDescription = {
  id: "raise",
  name: "Erhöhen",
  icon: "raise",
  shortcut: null,
  kinds: ["wall", "slab", "stair"],
  hotspots: ["body"],
  multiply: "raise",
  use: useRaiseAction,
};

/** What the Edit Action „Erhöhen“ gives the tools of the floor plan. */
export interface RaiseAction extends EditActionInstance {
  /** Whether „Erhöhen“ is on: from its start until Enter or a cancel. */
  readonly active: boolean;
  /** Nothing: raising leaves the plan as it is. */
  readonly preview: readonly PreviewShape[];
  /** What the hint text says while it is on; `null` otherwise. */
  readonly hint: string | null;
  /** The tracker with the one field „Höhenunterschied“ while it is on; `null` otherwise. */
  readonly field: PointerField | null;
  /**
   * „Erhöhen“ from the Pet Palette: opens the field for the height difference; the click
   * plays no part.
   */
  readonly start: () => void;
  /**
   * „Multiplizieren“ with Erhöhen after its dialog: opens the field for the height difference
   * of `entityIds`, whose Enter lays out the row instead; a click `from` plays no part.
   */
  readonly multiply: StartRow;
  /** Hands the Edit Action the pointer of the viewport: a click in the plan cancels it. */
  readonly onPointer: (pointer: ViewportPointer) => void;
  /** Cancels „Erhöhen“; the selection stays. Whether it was on. */
  readonly cancel: () => boolean;
}

/** The tracker of „Erhöhen“ offers only the height difference. */
const RAISE_FIELDS: readonly TrackerField[] = ["dz"];

/** What is typed in the field and whether Enter found it no number. */
interface Typed {
  readonly text: string;
  readonly invalid: boolean;
}

/**
 * The Edit Action „Erhöhen“ on the selection `selection` of a view, outside the viewport, like in
 * ArchiCAD: started from the Pet Palette on the body (see {@link RaiseAction.start}), it opens
 * the tracker with the one field „Höhenunterschied“ at the pointer, in the length unit of
 * the project, which may be negative and a sum (see {@link parseLength}); the hint says
 * „Höhenunterschied tippen, Enter erhöht, Escape bricht ab.“. Enter raises the selected
 * components through `BackendClient` by that difference, in the change „Transformieren“
 * without copies: their base offset and the z of their axes change by it, and every
 * connection stays. A difference of 0 raises nothing; one that is no number marks the field
 * and raises nothing. Escape in the field and a click in the plan cancel it. The answer of
 * the backend goes to `handleChange`.
 *
 * „Multiplizieren“ (see {@link RaiseAction.multiply}): after the dialog, Enter lays out the row
 * the dialog sets with the height difference typed (see {@link rowOf}), in the change
 * „Multiplizieren“, and the copies go to `onCopied`.
 */
function useRaiseAction({ selection, handleChange }: EditActionContext): RaiseAction {
  // The copies of a row are selected afterwards.
  const onCopied = selection.selectNew;
  const backend = useBackend();
  const units = useUnits();
  const [typed, setTyped] = useState<Typed | null>(null);
  // The row of „Multiplizieren“ Enter lays out, of these components; `null` for raising.
  const [row, setRow] = useState<{
    readonly multiplication: Multiplication;
    readonly entityIds: readonly string[];
  } | null>(null);
  const multiplyRow = useMultiplying({ handleChange, onCopied });
  const active = typed !== null;

  const cancel = () => {
    setTyped(null);
    setRow(null);
    return active;
  };

  async function raise(entityIds: string[], difference: number): Promise<void> {
    handleChange(
      await backend.transformObjects({
        entityIds,
        transformation: { kind: "raise", difference },
        copies: 0,
      }),
    );
  }

  /** Enter: raises by the difference typed; 0 raises nothing, no number marks the field. */
  const finish = (current: Typed) => {
    const difference = parseLength(current.text, units);
    if (difference === null) {
      setTyped({ ...current, invalid: true });
      return;
    }
    const subjects = row?.entityIds ?? [...selection.ids];
    endTransformation({
      transformation: { kind: "raise", difference },
      subjects,
      changes: difference !== 0,
      multiplication: row?.multiplication ?? null,
      copying: null,
      multiplyRow,
      end: cancel,
      keepOn: cancel,
      transform: () => raise([...subjects], difference),
    });
  };

  const field: PointerField | null =
    typed === null
      ? null
      : {
          fields: RAISE_FIELDS,
          texts: { ...EMPTY_TEXTS, dz: typed.text },
          live: EMPTY_TEXTS,
          focus: "dz",
          invalid: new Set<TrackerField>(typed.invalid ? ["dz"] : []),
          onChange: (_field, text) => setTyped({ text, invalid: false }),
          onTab: () => {},
          onEnter: () => finish(typed),
          onEscape: () => {
            cancel();
          },
        };

  return {
    active,
    preview: [],
    hint: active ? "Höhenunterschied tippen, Enter erhöht, Escape bricht ab." : null,
    field,
    start: () => setTyped({ text: "", invalid: false }),
    multiply: (multiplication, entityIds) => {
      setRow({ multiplication, entityIds });
      setTyped({ text: "", invalid: false });
    },
    onPointer: (pointer) => {
      if (pointer.kind === "click") {
        cancel();
      }
    },
    cancel,
  };
}
