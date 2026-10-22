import { useState } from "react";

import { useBackend } from "../backend/BackendContext";
import type { PreviewShape, ViewportPointer } from "../viewport";
import type { ChangeHandler } from "./Changes";
import { EMPTY_TEXTS, type PointerField, type TrackerField } from "./PointerField";
import { parseLength, useUnits } from "./Units";

/** What the mode „Erhöhen“ gives the tools of the floor plan. */
export interface RaiseMode {
  /** Whether „Erhöhen“ is on: from its start until Enter or a cancel. */
  readonly active: boolean;
  /** Nothing: raising leaves the plan as it is. */
  readonly preview: readonly PreviewShape[];
  /** What the hint text says while it is on; `null` otherwise. */
  readonly hint: string | null;
  /** The tracker with the one field „Höhenunterschied“ while it is on; `null` otherwise. */
  readonly field: PointerField | null;
  /** „Erhöhen“ from the Pet Palette: opens the field for the height difference. */
  readonly start: () => void;
  /** Hands the mode the pointer of the viewport: a click in the plan cancels it. */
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
 * The mode „Erhöhen“ on the selection `selection` of a view, outside the viewport, like in
 * ArchiCAD: started from the Pet Palette on the body (see {@link RaiseMode.start}), it opens
 * the tracker with the one field „Höhenunterschied“ at the pointer, in the length unit of
 * the project, which may be negative and a sum (see {@link parseLength}); the hint says
 * „Höhenunterschied tippen, Enter erhöht, Escape bricht ab.“. Enter raises the selected
 * components through `BackendClient` by that difference, in the change „Transformieren“
 * without copies: their base offset and the z of their axes change by it, and every
 * connection stays. A difference of 0 raises nothing; one that is no number marks the field
 * and raises nothing. Escape in the field and a click in the plan cancel it. The answer of
 * the backend goes to `handleChange`.
 */
export function useRaiseMode({
  selection,
  handleChange,
}: {
  selection: ReadonlySet<string>;
  handleChange: ChangeHandler;
}): RaiseMode {
  const backend = useBackend();
  const units = useUnits();
  const [typed, setTyped] = useState<Typed | null>(null);
  const active = typed !== null;

  const cancel = () => {
    setTyped(null);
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
    cancel();
    if (difference !== 0) {
      void raise([...selection], difference);
    }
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
    onPointer: (pointer) => {
      if (pointer.kind === "click") {
        cancel();
      }
    },
    cancel,
  };
}
