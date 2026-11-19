import { useRef } from "react";

import { useBackend } from "../backend/BackendContext";
import { useAction } from "../layout/contract";
import { useShortcuts } from "../shortcuts/useShortcuts";
import { createdIds, type ChangeHandler } from "./Changes";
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
 * Kopieren, Ausschneiden and Einfügen (#325) of the floor plan of the Storey `storeyId` or of
 * the tab 3D, like in Archicad, while the calling component is mounted: as the entries
 * „Ausschneiden (Strg+X)“, „Kopieren (Strg+C)“ and „Einfügen (Strg+V)“ of the menu
 * *Bearbeiten*, as their keys
 * (see {@link useShortcuts}, so not in an input field or a dialog, where they stay the
 * field's own text commands) and as the entries it gives for the context menu.
 *
 * „Kopieren“ hands the `selection` to `copyToClipboard`: the backend keeps the components as
 * they are now, in its own Zwischenablage, not in the clipboard of the system. „Ausschneiden“
 * first calls `before`, then copies and deletes the selection like „Löschen“ (the Undo Step
 * „Löschen“). Both are greyed out without a selection. „Einfügen“, greyed out while the Zwischenablage is empty,
 * first calls `before` (e.g. back to „Auswahl“, so an input begun stops), then puts the copies
 * on this Storey with `pasteFromClipboard`, at the same place and with the same offset from
 * the Storey, as the Undo Step „Einfügen“; afterwards exactly the pasted components are
 * selected, to be moved at once. Every answer of the backend goes to `handleChange`, which
 * shows a message as a toast; while one waits, the same key sends nothing again.
 */
export function useClipboardActions({
  storeyId,
  selection,
  before,
  handleChange,
}: {
  /** The Storey to paste on; `null` without one, then Einfügen stays greyed out. */
  storeyId: string | null;
  selection: Selection;
  before: () => void;
  handleChange: ChangeHandler;
}): readonly ContextMenuItem[] {
  const backend = useBackend();
  const [clipboardFilled, setFilled] = useSessionSetting(CLIPBOARD_FILLED);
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

  /** Copies `entityIds` into the Zwischenablage; whether it holds them now. */
  const copyIds = async (entityIds: string[]) => {
    const result = await backend.copyToClipboard(entityIds);
    if (result.status === "error") {
      handleChange(result);
      return false;
    }
    setFilled(true);
    return true;
  };

  const selected = selection.ids.size > 0;
  const copy = () => {
    if (selected) {
      once(async () => void (await copyIds([...selection.ids])));
    }
  };
  const cut = () => {
    if (!selected) {
      return;
    }
    const entityIds = [...selection.ids];
    once(async () => {
      before();
      if (!(await copyIds(entityIds))) {
        return;
      }
      if (handleChange(await backend.deleteObjects(entityIds)) === "accepted") {
        selection.clear();
      }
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
        selection.selectNew(createdIds(result));
      }
    });
  };

  useAction({
    id: "cut",
    label: "Ausschneiden",
    title: "Ausschneiden (Strg+X)",
    menu: "edit",
    disabled: !selected,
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
