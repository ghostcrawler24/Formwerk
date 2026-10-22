import { useEffect, useLayoutEffect, useRef, useState } from "react";

import type { Transformation } from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import { leavesKeysAlone } from "../shortcuts/useShortcuts";
import type { PreviewShape, ProjectPoint } from "../viewport";
import type { ChangeHandler } from "./Changes";

/**
 * Whether a move, a rotation or a mirroring makes copies (Kopie, #147): none, it transforms
 * the selection itself (`"none"`); one copy, which ends it (`"one"`); or one copy per
 * click until Escape (`"several"`).
 */
export type CopyKind = "none" | "one" | "several";

/** What „Kopie mit Strg“ gives a mode of „Auswahl“. */
export interface Copying {
  /** Whether the next click of the mode makes a copy, and whether one or one per click. */
  readonly kind: CopyKind;
  /** The sign of the copy at `point`, „+“ or „++“, while a copy is on; none otherwise. */
  readonly preview: (point: ProjectPoint | null) => readonly PreviewShape[];
  /**
   * One copy of `entityIds` through `transformation` (the change „Transformieren“ with one
   * copy, the Undo Step „Kopieren“); the answer goes to `handleChange`, and the copies the
   * change created to `onCopied`, e.g. to select them.
   */
  readonly copy: (entityIds: readonly string[], transformation: Transformation) => Promise<void>;
  /** No copy again, e.g. at the end of the mode. */
  readonly reset: () => void;
}

/**
 * „Kopie mit Strg“ for a mode of „Auswahl“ while it is `active`, like in ArchiCAD: pressing
 * Strg once switches a copy on, which the next click makes instead of moving, rotating or
 * mirroring the selection („+“ at the pointer); pressing it again switches it off. Strg+Alt
 * (pressed together, in either order) switches on a copy per click until Escape („++“), and
 * off again. A key pressed while Strg is down, e.g. Strg+Z or Strg+V, undoes what that Strg
 * switched, so a shortcut switches nothing. Like the shortcuts
 * (see `leavesKeysAlone` of `useShortcuts`), keys typed into an input field, the Eingabefeld
 * am Zeiger included, and all keys while a dialog is open are left alone (US 134). The copies
 * the backend creates go to `onCopied`.
 */
export function useCopying({
  active,
  handleChange,
  onCopied,
}: {
  active: boolean;
  handleChange: ChangeHandler;
  onCopied: (entityIds: readonly string[]) => void;
}): Copying {
  const backend = useBackend();
  const [kind, setKind] = useState<CopyKind>("none");
  // The modifier keys down since the first of them, and the kind before they were pressed.
  const chord = useRef<{ alt: boolean; before: CopyKind } | null>(null);
  const latestKind = useRef(kind);
  useLayoutEffect(() => {
    latestKind.current = kind;
  });

  useEffect(() => {
    if (!active) {
      chord.current = null;
      return;
    }
    const down = (event: KeyboardEvent) => {
      if (event.repeat || leavesKeysAlone(event.target)) {
        return;
      }
      const modifier = event.key === "Control" || event.key === "Alt";
      if (!modifier) {
        // Strg as part of a shortcut switches nothing.
        if (chord.current !== null) {
          setKind(chord.current.before);
          chord.current = null;
        }
        return;
      }
      const before = chord.current?.before ?? latestKind.current;
      const alt = (chord.current?.alt ?? false) || event.altKey || event.key === "Alt";
      chord.current = { alt, before };
      if (event.ctrlKey || event.key === "Control") {
        const switched: CopyKind = alt ? "several" : "one";
        setKind(before === switched ? "none" : switched);
      }
    };
    const up = (event: KeyboardEvent) => {
      if (event.key === "Control" || event.key === "Alt") {
        chord.current = null;
      }
    };
    window.addEventListener("keydown", down);
    window.addEventListener("keyup", up);
    return () => {
      window.removeEventListener("keydown", down);
      window.removeEventListener("keyup", up);
    };
  }, [active]);

  return {
    kind,
    preview: (point) =>
      kind === "none" || point === null
        ? []
        : [{ kind: "copySign", point, several: kind === "several" }],
    copy: async (entityIds, transformation) => {
      const result = await backend.transformObjects({
        entityIds: [...entityIds],
        transformation,
        copies: 1,
      });
      if (handleChange(result) === "accepted" && result.status === "ok") {
        onCopied(
          result.data.entries
            .filter((entry) => entry.operation === "created")
            .map((entry) => entry.entityId),
        );
      }
    },
    reset: () => {
      chord.current = null;
      setKind("none");
    },
  };
}
