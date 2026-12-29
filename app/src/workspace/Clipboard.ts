import { useRef } from "react";

import { useBackend, useBackendActivity } from "../backend/BackendContext";
import { useAction } from "../layout/contract";
import { useShortcuts } from "../shortcuts/useShortcuts";
import type { ProjectPoint } from "../viewport";
import { createdIds, type ChangeHandler } from "./Changes";
import { placeOf, type PlacingScene } from "./CommentBubbles";
import type { ContextMenuItem } from "./ContextMenu";
import type { Selection } from "./Selection";
import { sessionSetting, useSessionSetting } from "./SessionSettings";

/**
 * Whether the Zwischenablage of the app holds something (#325), for the session of the
 * project: the backend keeps what it holds, as long as the project is open, over every change
 * of Storey; it is empty again when a project is opened.
 */
export const CLIPBOARD_FILLED = sessionSetting<boolean>(false);

/**
 * Where the originals of the components in the Zwischenablage lay when they were copied
 * (#426): the Storey they all lie on, and where each stood there (see {@link placeOf}).
 */
export interface ClipboardOrigin {
  readonly storeyId: string;
  readonly places: readonly { readonly entityId: string; readonly point: ProjectPoint }[];
}

/**
 * Where the originals of the Zwischenablage lay; `null` when they come from several Storeys,
 * from a view of a branch or from „Ausschneiden“ (the originals are gone), and while it is
 * empty (#426).
 */
export const CLIPBOARD_ORIGIN = sessionSetting<ClipboardOrigin | null>(null);

/** A scene of a Storey of the project, as far as the Zwischenablage needs it. */
export type ClipboardScene = PlacingScene & { readonly storeyId: string };

/**
 * What the hint text says after „Einfügen“ put `count` copies on a Storey (#426): with
 * `onOriginals`, where their originals still lie as they did when copied, that they lie
 * exactly on them.
 */
export function pastedHint(count: number, onOriginals: boolean): string {
  if (count === 1) {
    return onOriginals
      ? "1 Element eingefügt. Es liegt genau auf seinem Original."
      : "1 Element eingefügt.";
  }
  return onOriginals
    ? `${count} Elemente eingefügt. Sie liegen genau auf ihren Originalen.`
    : `${count} Elemente eingefügt.`;
}

/** Where `entityIds` lie in `scenes`, if all on one Storey; `null` otherwise. */
function originOf(
  scenes: readonly ClipboardScene[],
  entityIds: readonly string[],
): ClipboardOrigin | null {
  for (const scene of scenes) {
    const places = entityIds.flatMap((entityId) => {
      const point = placeOf(scene, entityId);
      return point === null ? [] : [{ entityId, point }];
    });
    if (places.length === entityIds.length) {
      return { storeyId: scene.storeyId, places };
    }
  }
  return null;
}

/**
 * Whether the originals of `origin` still lie on the Storey `storeyId` of `scenes`, each where
 * it stood when copied: neither deleted nor moved since.
 */
function onOriginals(
  origin: ClipboardOrigin | null,
  storeyId: string,
  scenes: readonly ClipboardScene[],
): boolean {
  const scene = scenes.find((candidate) => candidate.storeyId === storeyId);
  return (
    origin?.storeyId === storeyId &&
    scene !== undefined &&
    origin.places.every(({ entityId, point }) => {
      const now = placeOf(scene, entityId);
      return now !== null && now.x === point.x && now.y === point.y;
    })
  );
}

/**
 * Kopieren, Ausschneiden and Einfügen (#325) of the floor plan of the Storey `storeyId` or of
 * the tab 3D, like in Archicad, while the calling component is mounted: as the entries
 * „Ausschneiden (Strg+X)“, „Kopieren (Strg+C)“ and „Einfügen (Strg+V)“ of the menu
 * *Bearbeiten*, as their keys
 * (see {@link useShortcuts}, so not in an input field or a dialog, where they stay the
 * field's own text commands) and as the entries it gives for the context menu.
 *
 * With a Markierungsbereich, „Kopieren“ and „Ausschneiden“ take only the `subjects`, the
 * selected components in it (#473); without any, they do nothing.
 *
 * „Kopieren“ hands the `selection` to `copyToClipboard`: the backend keeps the components as
 * they are now, in its own Zwischenablage, not in the clipboard of the system. „Ausschneiden“
 * first calls `before`, then copies and deletes the selection like „Löschen“ (the Undo Step
 * „Löschen“); what it did not cut stays selected. Both are greyed out without a selection, and
 * with one of the components `undrawn` in it, which only „Löschen“ and „Auf Geschoss“ change.
 * „Einfügen“, greyed out while the Zwischenablage is empty,
 * first calls `before` (e.g. back to „Auswahl“, so an input begun stops), then puts the copies
 * on this Storey with `pasteFromClipboard`, at the same place and with the same offset from
 * the Storey, as the Undo Step „Einfügen“; afterwards exactly the pasted components are
 * selected, to be moved at once, and the hint text says how many were pasted, and when it was
 * on the Storey they were copied from and the originals still lie in `scenes` where they
 * stood then, that they lie exactly on their originals (#426). Every answer of the backend
 * goes to `handleChange`, which shows a message as a toast; while one waits, the same key
 * sends nothing again.
 */
export function useClipboardActions({
  storeyId,
  scenes,
  selection,
  undrawn,
  subjects,
  before,
  handleChange,
}: {
  /** The Storey to paste on; `null` without one, then Einfügen stays greyed out. */
  storeyId: string | null;
  /**
   * The scenes of the Storeys the view shows, as they are now: where the selection lies when
   * it is copied, and whether its originals still lie there at Einfügen.
   */
  scenes: readonly ClipboardScene[];
  selection: Selection;
  /** The components a selection takes though no view draws them, e.g. a Freiform (#554). */
  undrawn: readonly string[];
  /** What of the selection to copy or cut; `null` for nothing of it (see `useMarqueeSubjects`). */
  subjects: () => string[] | null;
  before: () => void;
  handleChange: ChangeHandler;
}): readonly ContextMenuItem[] {
  const backend = useBackend();
  const activity = useBackendActivity();
  const [clipboardFilled, setFilled] = useSessionSetting(CLIPBOARD_FILLED);
  const [origin, setOrigin] = useSessionSetting(CLIPBOARD_ORIGIN);
  const filled = clipboardFilled && storeyId !== null;
  const busy = useRef(false);

  /** Runs `work` unless one runs still. */
  const once = (work: () => Promise<void>) => {
    if (busy.current) {
      return;
    }
    busy.current = true;
    void work().finally(() => {
      busy.current = false;
    });
  };

  /**
   * Copies `entityIds` into the Zwischenablage, whose originals lie at `origin` (`null` with
   * „Ausschneiden“: they go); whether it holds them now.
   */
  const copyIds = async (entityIds: string[], origin: ClipboardOrigin | null) => {
    const result = await backend.copyToClipboard(entityIds);
    if (result.status === "error") {
      handleChange(result);
      return false;
    }
    setFilled(true);
    setOrigin(origin);
    return true;
  };

  const selected = selection.ids.size > 0 && !undrawn.some((id) => selection.ids.has(id));
  const copy = () => {
    const entityIds = selected ? subjects() : null;
    if (entityIds !== null) {
      once(async () => void (await copyIds(entityIds, originOf(scenes, entityIds))));
    }
  };
  const cut = () => {
    const entityIds = selected ? subjects() : null;
    if (entityIds === null) {
      return;
    }
    once(async () => {
      before();
      // Copied and deleted in one step: what is sent meanwhile comes after it.
      await activity.inOrder(async (inTurn) => {
        if (!(await copyIds(entityIds, null))) {
          return;
        }
        if (handleChange(await inTurn.deleteObjects(entityIds)) === "accepted") {
          selection.select(entityIds, "remove");
        }
      });
    });
  };
  const paste = () => {
    if (!filled || storeyId === null) {
      return;
    }
    once(async () => {
      before();
      const result = await backend.pasteFromClipboard(storeyId);
      if (handleChange(result) === "accepted") {
        const created = createdIds(result);
        selection.selectNew(
          created,
          pastedHint(created.length, onOriginals(origin, storeyId, scenes)),
        );
      }
    });
  };

  useAction({
    id: "cut",
    label: "Ausschneiden",
    title: "Ausschneiden (Strg+X)",
    menu: "edit",
    disabled: !selected,
    changesProject: true,
    run: cut,
  });
  useAction({
    id: "copy",
    label: "Kopieren",
    title: "Kopieren (Strg+C)",
    menu: "edit",
    disabled: !selected,
    run: copy,
  });
  useAction({
    id: "paste",
    label: "Einfügen",
    title: "Einfügen (Strg+V)",
    menu: "edit",
    disabled: !filled,
    changesProject: true,
    run: paste,
  });
  useShortcuts({ "Ctrl+C": copy, "Ctrl+X": cut, "Ctrl+V": paste });

  return [
    { id: "cut", label: "Ausschneiden", disabled: !selected, run: cut },
    { id: "copy", label: "Kopieren", disabled: !selected, run: copy },
    { id: "paste", label: "Einfügen", disabled: !filled, run: paste },
  ];
}

/**
 * Kopieren in a view on the Model Branch `branch` (#389), only to look at, while the calling
 * component is mounted: „Kopieren (Strg+C)“ in the menu *Bearbeiten*, as its key and as the
 * entry it gives for the context menu, hands the `selection` to `branchCopyToClipboard`, which
 * keeps the components as the last commit of the branch has them in the Zwischenablage of the
 * app; „Einfügen“ in a view of the current branch then puts copies with new IDs there.
 * „Ausschneiden“ and „Einfügen“ stand greyed out and their keys do nothing: the view changes
 * nothing. An error of the backend goes to `handleChange`.
 */
export function useBranchClipboardActions({
  branch,
  selection,
  handleChange,
}: {
  branch: string;
  selection: Selection;
  handleChange: ChangeHandler;
}): ContextMenuItem {
  const backend = useBackend();
  const [, setFilled] = useSessionSetting(CLIPBOARD_FILLED);
  const busy = useRef(false);
  const selected = selection.ids.size > 0;
  const copy = () => {
    if (!selected || busy.current) {
      return;
    }
    busy.current = true;
    const entityIds = [...selection.ids];
    void backend
      .branchCopyToClipboard(branch, entityIds)
      .then((result) => {
        if (result.status === "error") {
          handleChange(result);
        } else {
          setFilled(true);
        }
      })
      .finally(() => {
        busy.current = false;
      });
  };
  const nothing = () => undefined;
  useAction({
    id: "cut",
    label: "Ausschneiden",
    title: "Ausschneiden (Strg+X)",
    menu: "edit",
    disabled: true,
    run: nothing,
  });
  useAction({
    id: "copy",
    label: "Kopieren",
    title: "Kopieren (Strg+C)",
    menu: "edit",
    disabled: !selected,
    run: copy,
  });
  useAction({
    id: "paste",
    label: "Einfügen",
    title: "Einfügen (Strg+V)",
    menu: "edit",
    disabled: true,
    run: nothing,
  });
  useShortcuts({ "Ctrl+C": copy });
  return { id: "copy", label: "Kopieren", disabled: !selected, run: copy };
}
