import type { BackendClient } from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import { useAction } from "../layout/contract";
import { doneAtOnce, useChangeAction, useSendChange } from "./ChangeAction";
import type { ChangeHandler } from "./Changes";
import type { NestableComponents } from "./ComponentListSource";
import type { ContextMenuItem } from "./ContextMenu";
import type { EditActionContext, EditActionDescription } from "./EditActions";
import { useHostPick } from "./HostPick";

/** Why „Aus Block lösen“ is greyed out. */
const IN_NO_COMPONENT = "Sitzt in keinem Bauteil.";

/**
 * The Edit Action „In Block aufnehmen“ (#642): the Freiformen and Objekte of the selection sit
 * in the component the next click names, with all that sits in them (see
 * {@link useTakeIntoBlock}).
 */
export const TAKE_INTO_BLOCK_ACTION: EditActionDescription = {
  id: "take-into-block",
  name: "In Block aufnehmen",
  icon: "take-into-block",
  shortcut: null,
  kinds: ["freeform", "genericObject"],
  withoutTool: true,
  hotspots: [],
  contextMenu: true,
  topbarOrder: 7,
  use: (context) => doneAtOnce(useTakeIntoBlock(targetOf(context))),
};

/**
 * The Edit Action „Aus Block lösen“ (#642), done at once: the Freiformen and Objekte of the
 * selection stand alone again, on the Storey of their topmost Block; greyed out while none of
 * them sits in a component (see {@link useReleaseFromBlock}).
 */
export const RELEASE_FROM_BLOCK_ACTION: EditActionDescription = {
  id: "release-from-block",
  name: "Aus Block lösen",
  icon: "release-from-block",
  shortcut: null,
  kinds: ["freeform", "genericObject"],
  withoutTool: true,
  hotspots: [],
  contextMenu: true,
  refusal: (selection, _walls, place) =>
    hostedOf(selection, place?.nestable ?? NONE).length === 0 ? IN_NO_COMPONENT : null,
  topbarOrder: 8,
  use: (context) => doneAtOnce(useReleaseFromBlock(targetOf(context))),
};

const NONE: NestableComponents = new Map();

/** Those of `selection` that may sit in another component: the Freiformen and Objekte. */
export function nestableOf(
  selection: ReadonlySet<string>,
  nestable: NestableComponents,
): readonly string[] {
  return [...selection].filter((id) => nestable.has(id));
}

/** Those of them that sit in another component now. */
function hostedOf(selection: ReadonlySet<string>, nestable: NestableComponents): readonly string[] {
  return [...selection].filter((id) => nestable.get(id)?.hostId != null);
}

/** What the two actions work on in a view. */
interface BlockMoveTarget {
  /** The IDs selected in the view. */
  readonly ids: ReadonlySet<string>;
  /** The Freiformen and Objekte of the project. */
  readonly nestable: NestableComponents;
  /** Stops an input begun on the selection. */
  readonly before: () => void;
  /** Takes the answer of the backend. */
  readonly handleChange: ChangeHandler;
}

function targetOf({
  selection,
  nestable = NONE,
  before,
  handleCommand,
}: EditActionContext): BlockMoveTarget {
  return { ids: selection.ids, nestable, before, handleChange: handleCommand };
}

/**
 * „In Block aufnehmen“ among the commands of the topbar while the calling component is mounted,
 * greyed out without a Freiform or Objekt in the selection: it lets the user choose the host of
 * all of them (see {@link HostPick}); pressed again it ends the choice. Returns its run.
 */
function useTakeIntoBlock({ ids, nestable, before }: BlockMoveTarget): () => void {
  const hostPick = useHostPick();
  const entityIds = nestableOf(ids, nestable);
  const run = () => {
    before();
    if (entityIds.length > 0) {
      hostPick.start(entityIds);
    }
  };
  useAction({
    id: TAKE_INTO_BLOCK_ACTION.id,
    icon: TAKE_INTO_BLOCK_ACTION.icon,
    label: TAKE_INTO_BLOCK_ACTION.name,
    title: "Die gewählten Freiformen und Objekte in ein anderes Bauteil setzen",
    changesProject: true,
    disabled: entityIds.length === 0 && !hostPick.on,
    pressed: hostPick.on,
    run: () => {
      if (!hostPick.cancel()) {
        run();
      }
    },
  });
  return run;
}

/**
 * „Aus Block lösen“ likewise, greyed out while no Freiform or Objekt of the selection sits in a
 * component: it takes all that do out of their hosts, as one change and one Undo Step.
 */
function useReleaseFromBlock({ ids, nestable, before, handleChange }: BlockMoveTarget): () => void {
  const backend = useBackend();
  const entityIds = hostedOf(ids, nestable);
  return useChangeAction({
    action: {
      id: RELEASE_FROM_BLOCK_ACTION.id,
      icon: RELEASE_FROM_BLOCK_ACTION.icon,
      label: RELEASE_FROM_BLOCK_ACTION.name,
      title:
        "Die gewählten Freiformen und Objekte aus ihrem Bauteil lösen: Sie stehen wieder allein",
    },
    subject: entityIds.length === 0 ? null : entityIds,
    before,
    send: (hosted) => releaseFromBlock(backend, hosted),
    handleChange,
  }).run;
}

/** Takes the components `hosted` out of their hosts. */
function releaseFromBlock(backend: BackendClient, hosted: readonly string[]) {
  return backend.moveIntoBlock({ entityIds: [...hosted], hostRef: null });
}

/** Both actions among the commands of a view without Edit Actions, the tab 3D. */
export function useBlockMoveActions(target: BlockMoveTarget): void {
  useTakeIntoBlock(target);
  useReleaseFromBlock(target);
}

/**
 * The entries of the context menu of the panel *Bauteile* for the components `ids`: a Freiform
 * without a body in any view is right-clicked there. None without a Freiform or Objekt.
 */
export function useBlockMoveMenu(
  nestable: NestableComponents,
  handleChange: ChangeHandler,
): (ids: ReadonlySet<string>) => readonly ContextMenuItem[] {
  const backend = useBackend();
  const hostPick = useHostPick();
  const release = useSendChange({
    before: hostPick.cancel,
    send: (hosted: readonly string[]) => releaseFromBlock(backend, hosted),
    handleChange,
  });
  return (ids) => {
    const entityIds = nestableOf(ids, nestable);
    const hosted = hostedOf(ids, nestable);
    return entityIds.length === 0
      ? []
      : [
          {
            id: TAKE_INTO_BLOCK_ACTION.id,
            label: TAKE_INTO_BLOCK_ACTION.name,
            changesProject: true,
            run: () => hostPick.start(entityIds),
          },
          {
            id: RELEASE_FROM_BLOCK_ACTION.id,
            label: RELEASE_FROM_BLOCK_ACTION.name,
            changesProject: true,
            disabled: hosted.length === 0,
            run: () => release(hosted),
          },
        ];
  };
}
