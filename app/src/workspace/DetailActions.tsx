import { useLayoutEffect, useRef } from "react";

import type { OpeningDetailEntry } from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import { useAction, useDialogFor, useLayoutContract } from "../layout/contract";
import { doneAtOnce, useChangeAction, useSendChange } from "./ChangeAction";
import { createdIds, type ChangeHandler } from "./Changes";
import { useNestableComponents, type DetailComponents } from "./ComponentListSource";
import type { ContextMenuItem } from "./ContextMenu";
import type { EditActionContext, EditActionDescription } from "./EditActions";
import { useHostPick } from "./HostPick";
import { withoutHosted } from "./SelectedDetails";
import "./DetailActions.css";

const NO_DETAILS: DetailComponents = { openings: new Set(), parts: new Map() };

/**
 * Why „Detail fördern“ is refused on several openings: each has details of its own, and what
 * they share is a matter of their type.
 */
const ONE_OPENING =
  "Nur eine Öffnung auf einmal: Jede hat ihre eigenen Details. Für mehrere gilt ihr Typ.";

/** Why „Detail zurücknehmen“ is refused on several details. */
const ONE_PART = "Nur ein Detail auf einmal. „Löschen“ nimmt mehrere zurück.";

/** Why there is nothing left to promote in `openingId`, which has `details`. */
function noneLeft(openingId: string, details: readonly OpeningDetailEntry[]): string {
  return details.length === 0
    ? `${openingId} hat kein Detail, das sich fördern lässt.`
    : `Jedes Detail von ${openingId} ist schon gefördert.`;
}

/**
 * The Edit Action „Detail fördern“ (#647, ADR 0022) on a window or door: a dialog names the
 * details it has that are not promoted, and the chosen one becomes a component of its own, a
 * `part`, which is then selected. One opening at a time.
 */
export const PROMOTE_DETAIL_ACTION: EditActionDescription = {
  id: "promote-detail",
  name: "Detail fördern",
  icon: "promote-detail",
  shortcut: null,
  kinds: ["window", "door"],
  hotspots: ["body"],
  contextMenu: true,
  refusal: (selection) => (selection.size === 1 ? null : ONE_OPENING),
  topbarOrder: 9,
  use: (context) => doneAtOnce(usePromoteDetail(targetOf(context))),
};

/**
 * The Edit Action „Detail zurücknehmen“ (#647), done at once: the promoted detail of the selection
 * belongs to its window or door again, which is then selected; refused while other components sit
 * in it. One detail at a time; „Löschen“ takes back several.
 */
export const DEMOTE_DETAIL_ACTION: EditActionDescription = {
  id: "demote-detail",
  name: "Detail zurücknehmen",
  icon: "demote-detail",
  shortcut: null,
  kinds: ["part"],
  withoutTool: true,
  hotspots: [],
  contextMenu: true,
  refusal: (selection, _walls, place) => demoteRefusal(selection, place?.details ?? NO_DETAILS),
  topbarOrder: 10,
  use: (context) => doneAtOnce(useDemoteDetail(targetOf(context))),
};

/**
 * The Edit Action „Host auswählen“ (#647) in the Pet Palette of a promoted detail: selects the
 * window or door it sits in, which a click in the plan no longer does while the detail is selected.
 */
export const SELECT_HOST_ACTION: EditActionDescription = {
  id: "select-host",
  name: "Host auswählen",
  icon: "select-host",
  shortcut: null,
  kinds: ["part"],
  withoutTool: true,
  hotspots: [],
  use: ({ selection, details = NO_DETAILS, before }) =>
    doneAtOnce(() => {
      const hosts = partsOf(selection.ids, details).map((id) => details.parts.get(id)!.hostId);
      before();
      selection.select(hosts);
    }),
};

/** What the two actions work on in a view. */
interface DetailTarget {
  /** The IDs selected in the view. */
  readonly ids: ReadonlySet<string>;
  readonly details: DetailComponents;
  /** Stops an input begun on the selection. */
  readonly before: () => void;
  /** Takes the answer of the backend. */
  readonly handleChange: ChangeHandler;
  /** Selects what a change made, see `Selection.selectNew`. */
  readonly selectNew: (entityIds: readonly string[]) => void;
}

function targetOf({
  selection,
  details = NO_DETAILS,
  before,
  handleCommand,
}: EditActionContext): DetailTarget {
  return {
    ids: selection.ids,
    details,
    before,
    handleChange: handleCommand,
    selectNew: selection.selectNew,
  };
}

/** The windows and doors in `ids`. */
function openingsOf(ids: ReadonlySet<string>, details: DetailComponents): readonly string[] {
  return [...ids].filter((id) => details.openings.has(id));
}

/** The promoted details in `ids`. */
function partsOf(ids: ReadonlySet<string>, details: DetailComponents): readonly string[] {
  return [...ids].filter((id) => details.parts.has(id));
}

/** Why the promoted detail in `ids` cannot be taken back; `null` if it can or there is none. */
function demoteRefusal(ids: ReadonlySet<string>, details: DetailComponents): string | null {
  const parts = partsOf(ids, details);
  if (parts.length > 1) {
    return ONE_PART;
  }
  const subblocks = details.parts.get(parts[0] ?? "")?.subblocks ?? [];
  return subblocks.length === 0
    ? null
    : `In ${parts[0]} ${subblocks.length === 1 ? "sitzt" : "sitzen"} noch ${subblocks.join(", ")}: ` +
        "erst mit „Aus Block lösen“ herausnehmen.";
}

/**
 * Sends „Detail fördern“ and „Detail zurücknehmen“ (see {@link useSendChange}) and selects what
 * they leave.
 */
function useDetailChanges({
  before,
  handleChange,
  selectNew,
}: Pick<DetailTarget, "before" | "handleChange" | "selectNew">) {
  const backend = useBackend();
  // The answer comes later: it goes to the view as it is then.
  const latest = useRef({ handleChange, selectNew });
  useLayoutEffect(() => {
    latest.current = { handleChange, selectNew };
  });
  const handleLatest: ChangeHandler = (result) => latest.current.handleChange(result);
  const promote = useSendChange({
    before,
    send: (of: { openingId: string; detail: string }) =>
      backend.promotePart({ entityId: of.openingId, part: of.detail }),
    handleChange: handleLatest,
    after: (status, _of, result) => {
      if (status === "accepted") {
        latest.current.selectNew(createdIds(result));
      }
    },
  });
  const demote = useSendChange({
    before,
    send: (of: { partId: string; hostId: string }) => backend.demotePart(of.partId),
    handleChange: handleLatest,
    after: (status, { hostId }) => {
      if (status === "accepted") {
        latest.current.selectNew([hostId]);
      }
    },
  });
  return {
    /** The details `openingId` has; `null` for an error, whose message is shown. */
    detailsOf: async (openingId: string): Promise<readonly OpeningDetailEntry[] | null> => {
      const answer = await backend.openingDetails(openingId);
      if (answer.status === "error") {
        latest.current.handleChange(answer);
        return null;
      }
      return answer.data;
    },
    promote,
    demote,
  };
}

/** The id of the dialog „Detail fördern“ with the layout contract. */
const PROMOTE_DETAIL_DIALOG = "promote-detail";

/** What the dialog is opened for: the window or door and all its details. */
interface PromoteDetailTarget {
  readonly openingId: string;
  readonly details: readonly OpeningDetailEntry[];
}

/**
 * „Detail fördern“ among the commands of the topbar while the calling component is mounted,
 * greyed out without exactly one window or door in the selection. Its run asks which details the
 * opening has and opens the dialog, which it registers.
 */
function usePromoteDetail(target: DetailTarget): () => void {
  const { details, before } = target;
  const ids = withoutHosted(target.ids, { details, nestable: useNestableComponents() });
  const changes = useDetailChanges(target);
  const openDialog = useDialogFor<PromoteDetailTarget>({
    id: PROMOTE_DETAIL_DIALOG,
    title: PROMOTE_DETAIL_ACTION.name,
    component: (of) => (
      <PromoteDetailDialog
        target={of}
        promote={(detail) => changes.promote({ openingId: of.openingId, detail })}
      />
    ),
  });
  const openings = openingsOf(ids, details);
  const run = () => {
    const [openingId] = ids;
    if (ids.size !== 1 || openingId === undefined) {
      return;
    }
    before();
    void changes.detailsOf(openingId).then((found) => {
      if (found !== null) {
        openDialog({ openingId, details: found });
      }
    });
  };
  useAction({
    id: PROMOTE_DETAIL_ACTION.id,
    icon: PROMOTE_DETAIL_ACTION.icon,
    label: PROMOTE_DETAIL_ACTION.name,
    title:
      openings.length > 0 && ids.size > 1
        ? ONE_OPENING
        : "Ein Detail des gewählten Fensters oder der Tür, z. B. den Rahmen, zu einem eigenen Bauteil machen",
    changesProject: true,
    disabled: openings.length !== 1 || ids.size !== 1,
    run,
  });
  return run;
}

/** „Detail zurücknehmen“ likewise, greyed out with the reason while it is refused. */
function useDemoteDetail({
  ids,
  details,
  before,
  handleChange,
  selectNew,
}: DetailTarget): () => void {
  const backend = useBackend();
  const refusal = demoteRefusal(ids, details);
  const [partId] = partsOf(ids, details);
  const host = details.parts.get(partId ?? "")?.hostId;
  return useChangeAction({
    action: {
      id: DEMOTE_DETAIL_ACTION.id,
      icon: DEMOTE_DETAIL_ACTION.icon,
      label: DEMOTE_DETAIL_ACTION.name,
      title: refusal ?? "Das gewählte Detail wieder zu einem Teil seines Fensters oder seiner Tür machen",
    },
    subject: partId === undefined || refusal !== null ? null : partId,
    before,
    send: (id) => backend.demotePart(id),
    handleChange,
    after: (status) => {
      if (status === "accepted" && host !== undefined) {
        selectNew([host]);
      }
    },
  }).run;
}

/** Both actions among the commands of a view without Edit Actions, the tab 3D. */
export function useDetailActions(target: DetailTarget): void {
  usePromoteDetail(target);
  useDemoteDetail(target);
}

/**
 * The entries of a context menu for the components `ids` that name the details themselves, e.g.
 * „Rahmen fördern“, without the dialog: in 3D and in the panel *Bauteile*. The one with the mesh
 * group `hit`, on which the user right-clicked, comes first. `null` without a window, a door or a
 * promoted detail in `ids`.
 */
export function useDetailMenu(
  details: DetailComponents,
  handleChange: ChangeHandler,
  selectNew: (entityIds: readonly string[]) => void,
): (
  ids: ReadonlySet<string>,
  hit?: string | null,
) => Promise<readonly ContextMenuItem[]> | null {
  const nestable = useNestableComponents();
  const changes = useDetailChanges({ before: useHostPick().cancel, handleChange, selectNew });

  const promoting = async (
    ids: ReadonlySet<string>,
    openingId: string,
    hit: string | null,
  ): Promise<readonly ContextMenuItem[]> => {
    const refused = (reason: string): readonly ContextMenuItem[] => [
      {
        id: PROMOTE_DETAIL_ACTION.id,
        label: PROMOTE_DETAIL_ACTION.name,
        disabled: true,
        reason,
        run: () => {},
      },
    ];
    if (withoutHosted(ids, { details, nestable }).size > 1) {
      return refused(ONE_OPENING);
    }
    const found = await changes.detailsOf(openingId);
    if (found === null) {
      return [];
    }
    const left = found.filter(({ partId }) => partId == null);
    if (left.length === 0) {
      return refused(noneLeft(openingId, found));
    }
    const isHit = ({ meshGroups }: OpeningDetailEntry) => hit !== null && meshGroups.includes(hit);
    return [...left.filter(isHit), ...left.filter((detail) => !isHit(detail))].map((detail) => ({
      id: `${PROMOTE_DETAIL_ACTION.id}-${detail.name}`,
      label: `${detail.label} fördern`,
      changesProject: true,
      run: () => changes.promote({ openingId, detail: detail.name }),
    }));
  };

  return (ids, hit = null) => {
    const [openingId] = openingsOf(ids, details);
    const [partId] = partsOf(ids, details);
    if (openingId === undefined && partId === undefined) {
      return null;
    }
    const reason = demoteRefusal(ids, details);
    const demoting: readonly ContextMenuItem[] =
      partId === undefined
        ? []
        : [
            {
              id: DEMOTE_DETAIL_ACTION.id,
              label: DEMOTE_DETAIL_ACTION.name,
              changesProject: true,
              disabled: reason !== null,
              reason,
              run: () => changes.demote({ partId, hostId: details.parts.get(partId)!.hostId }),
            },
          ];
    return openingId === undefined
      ? Promise.resolve(demoting)
      : promoting(ids, openingId, hit).then((items) => [...items, ...demoting]);
  };
}

/**
 * The dialog „Detail fördern“: a button for each detail of the opening that is not promoted;
 * one closes the dialog and promotes it. With none left it says why.
 */
function PromoteDetailDialog({
  target: { openingId, details },
  promote,
}: {
  target: PromoteDetailTarget;
  promote: (detail: string) => void;
}) {
  const contract = useLayoutContract();
  const left = details.filter(({ partId }) => partId == null);
  const close = () => contract.closeDialog(PROMOTE_DETAIL_DIALOG);
  return (
    <div className="dialog-form">
      <p>
        {left.length === 0
          ? noneLeft(openingId, details)
          : `Welches Detail von ${openingId} soll ein eigenes Bauteil werden?`}
      </p>
      {left.length > 0 && (
        <div className="detail-choice" role="group" aria-label="Details">
          {left.map(({ name, label }) => (
            <button
              key={name}
              type="button"
              className="btn"
              onClick={() => {
                close();
                promote(name);
              }}
            >
              {label}
            </button>
          ))}
        </div>
      )}
      <div className="dialog-buttons">
        <button type="button" className="btn" onClick={close}>
          {left.length === 0 ? "Schließen" : "Abbrechen"}
        </button>
      </div>
    </div>
  );
}
