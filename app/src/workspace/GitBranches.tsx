import {
  useCallback,
  useEffect,
  useId,
  useLayoutEffect,
  useRef,
  useState,
  type FormEvent,
  type KeyboardEvent,
} from "react";

import type {
  MergeState,
  ModelBranch,
  MovedId,
  ProjectState,
  SwitchChoice,
} from "../backend/BackendClient";
import { useBackend, useBackendActivity, useLockReason } from "../backend/BackendContext";
import { useDialog, useDialogFor, useLayoutContract } from "../layout/contract";
import { Icon } from "../layout/icons";
import { useDismiss } from "../layout/useDismiss";
import { useProjectStore } from "../project/ProjectContext";
import { useBranches } from "./Branches";
import { ContextMenu } from "./ContextMenu";
import { LockableButton } from "./LockableButton";
import { useOpenModelCommit } from "./ModelCommitDialog";
import { useUnsavedLostQuestion } from "./UnsavedLostDialog";

/** The id of the dialog „Neuer Branch“ with the layout contract. */
export const NEW_BRANCH_DIALOG = "new-branch";

/** The id of the dialog „Du hast Änderungen, die nicht committet sind“ (#361). */
export const SWITCH_CHANGES_DIALOG = "switch-with-changes";

/** The id of the dialog before a switch that loses something unsaved of a Saved View (#579). */
export const SWITCH_UNSAVED_DIALOG = "switch-with-unsaved";

/** The id of the dialog „Branch löschen“ (#361). */
export const DELETE_BRANCH_DIALOG = "delete-branch";

/** The id of the dialog „Kürzel ändern“ (#455). */
export const CHANGE_BRANCH_CODE_DIALOG = "change-branch-code";

/** The branch that is never deleted, as in the core. */
const MAIN_BRANCH = "main";

/** The progress of „In main mergen“ with GitHub while it fetches `main` (#464). */
const FETCHING = "Holen läuft…";

/** The notice when `main` has commits of its own that are not pushed and GitHub is ahead (#464). */
const PULL_FIRST =
  "main hat eigene Commits, die nicht gepusht sind, und auf GitHub ist main weiter: Erst diesen Pull abschließen, dann noch einmal „In main mergen“.";

const listOpeners = new Set<() => void>();

/**
 * Folds out the list of the branch button in the panel Git (#376), e.g. from the branch in the
 * status bar; the panel must be shown for it to be seen.
 */
export function openBranchList(): void {
  listOpeners.forEach((open) => open());
}

const switchRequests = new Set<(name: string, onSwitched: () => void) => void>();

/**
 * „Zu <name> wechseln“ from outside the list (#385), e.g. from the band of a view on another
 * branch: the same switch as a click on the branch in the list of the panel Git, with the
 * question about Working Changes (#361); `onSwitched` runs once the switch took place, by
 * whichever answer. A refusal of the core stands under the branch button.
 */
export function requestBranchSwitch(name: string, onSwitched: () => void): void {
  switchRequests.forEach((request) => request(name, onSwitched));
}

const deletionListeners = new Set<(name: string) => void>();

/**
 * Calls `listener` with the name of every branch deleted from the list (#393), until the
 * returned function takes it back: the views on it go back to the current branch.
 */
export function onBranchDeleted(listener: (name: string) => void): () => void {
  deletionListeners.add(listener);
  return () => void deletionListeners.delete(listener);
}

/**
 * The branch button in the head of the history of the panel „Git“ (#360, #376, #427): „⎇ <aktueller Branch> ▾“; a
 * click on it (or {@link openBranchList}) folds out a compact list of the Model Branches like
 * the Quick Pick of VS Code ({@link BranchList}): the branches by name, the current one marked
 * (`aria-current`); it only switches (#427), a new branch comes from the symbol button „Neuer
 * Branch…“ of the history, whose dialog {@link NEW_BRANCH_DIALOG} this component registers. A click on another
 * branch switches to it: the core loads the project from that branch, which `onChanged` hands
 * to the workspace, so the plans, 3D and every panel show it. Working Changes do not block it
 * for good (#361): the dialog {@link SWITCH_CHANGES_DIALOG} asks what to do with them, „Erst
 * committen…“ (the dialog „Model Commit“, then the switch), „Verwerfen und wechseln“ (after one
 * more question) or „Abbrechen“. Before it, the dialog {@link SWITCH_UNSAVED_DIALOG} asks if the
 * other branch lacks a Saved View with something unsaved (#579). When the core does not switch for another reason, its message
 * stands under the button until the next try.
 *
 * The context menu of a branch in the list offers „In <aktuell> mergen“ (#363, greyed out for
 * the current branch), which starts the merge of the branch into the current one: its state
 * goes to `onMergeStarted`, which registers its list in the tab „Merge“ of the left panel and
 * its views in the tab „Merge“ in the middle (#377), and these show themselves; a merge the
 * core refuses (Working Changes, nothing to merge, …) shows its message here instead.
 * „Branch aktualisieren“ (#459, only for the current branch other than `main`) starts the merge
 * of `main` into it the same way, with a Remote of `origin/main` after a Fetch. And
 * „Löschen“ (greyed out for the current branch and for `main`) deletes a branch; if it has
 * commits that stand in no other branch, the dialog {@link DELETE_BRANCH_DIALOG} asks first.
 * Before both, „View auf Branch öffnen“ (#385, greyed out for a branch without a commit) hands
 * the branch to `onOpenView`, which registers a view fixed on it, the current one too, and
 * answers with the ID of its tab, `null` without one; the tab is shown once it is there. A switch asked
 * for from elsewhere ({@link requestBranchSwitch}) takes the same way as one from the list.
 *
 * A branch that exists only in the Remote (#407) is listed with „nur auf dem Remote“; „Wechseln“
 * makes it a local branch with its Upstream, and its context menu offers nothing else.
 * Beside the name, the button shows how far the current branch is ahead of its Upstream and
 * behind it (#405, „↑2 ↓1“, as its description), as of the last Fetch or Push; nothing while
 * both are 0 or it has no Upstream.
 *
 * While a long action runs, the branches to switch to and what the context menu changes are
 * greyed out with the reason (#503); the list still shows.
 */
export function GitBranches({
  onChanged,
  onMergeStarted,
  onOpenView,
}: {
  onChanged: (state: ProjectState) => void;
  onMergeStarted: (merge: MergeState, moved?: readonly MovedId[]) => void;
  onOpenView: (branch: string) => string | null;
}) {
  const backend = useBackend();
  const activity = useBackendActivity();
  const locked = useLockReason();
  const contract = useLayoutContract();
  const { loaded, set } = useBranches();
  const { outdate } = useProjectStore();
  // A new branch changes no file; the state of the project anew lets everything that shows
  // the current branch, like the status bar, load it again.
  const created = (branches: readonly ModelBranch[]) => {
    set(branches);
    void backend.projectState().then((result) => {
      if (result.status === "ok") {
        activity.noteBranches(result.data, branches);
        onChanged(result.data);
      }
    });
  };
  const [menu, setMenu] = useState<{ x: number; y: number; branch: ModelBranch } | null>(null);
  // Why the core did not switch, until the next try.
  const [refusal, setRefusal] = useState<string | null>(null);
  // What „In main mergen“ does or asks for first (#464), until the next try.
  const [notice, setNotice] = useState<string | null>(null);
  useDialog({
    id: NEW_BRANCH_DIALOG,
    title: "Neuer Branch",
    component: <NewBranchDialog onCreated={created} />,
  });

  // „Kürzel ändern…“ of the current branch (#455); before the first opening there is no branch.
  const askForCode = useDialogFor<ModelBranch | undefined>({
    id: CHANGE_BRANCH_CODE_DIALOG,
    title: "Kürzel ändern",
    component: (branch) =>
      branch === undefined ? (
        <></>
      ) : (
        <ChangeBranchCodeDialog branch={branch} onChanged={created} />
      ),
  });

  const openModelCommit = useOpenModelCommit();
  // What runs once a switch asked for from elsewhere took place (#385).
  const afterSwitch = useRef<{ readonly name: string; readonly run: () => void } | null>(null);

  /**
   * Switches to `name`, with `choice` for Working Changes; `null` is the answer „nothing
   * yet“: if Working Changes block it, the dialog asks. Returns the core's message if the
   * switch did not take place for another reason, and `null` otherwise.
   */
  async function trySwitch(name: string, choice: SwitchChoice | null): Promise<string | null> {
    const result = await backend.switchBranch(name, choice);
    if (result.status === "ok") {
      onChanged(result.data);
      const after = afterSwitch.current;
      afterSwitch.current = null;
      if (after?.name === name) {
        after.run();
      }
      return null;
    }
    if (choice === null) {
      // The core's message is the same for every reason; Working Changes are asked for.
      const changes = await backend.workingChanges();
      if (changes.status === "ok" && changes.data.entries.length > 0) {
        askAboutChanges(name);
        return null;
      }
    }
    return result.error.message;
  }

  /** Switches to `name` without asking about unsaved Saved Views (again). */
  async function switchNow(name: string) {
    setRefusal(null);
    setRefusal(await trySwitch(name, null));
  }

  const askAboutUnsaved = useUnsavedLostQuestion(SWITCH_UNSAVED_DIALOG, onChanged);
  async function switchTo(name: string) {
    const commitId =
      loaded.kind === "loaded"
        ? (loaded.branches.find((branch) => branch.name === name)?.commitId ?? null)
        : null;
    setRefusal(null);
    setRefusal(await askAboutUnsaved(name, commitId, () => trySwitch(name, null)));
  }

  // A switch asked for from elsewhere, e.g. the band of a view on another branch (#385).
  const latestSwitchTo = useRef(switchTo);
  useLayoutEffect(() => {
    latestSwitchTo.current = switchTo;
  });
  useEffect(() => {
    const request = (name: string, onSwitched: () => void) => {
      afterSwitch.current = { name, run: onSwitched };
      void latestSwitchTo.current(name);
    };
    switchRequests.add(request);
    return () => void switchRequests.delete(request);
  }, []);

  // The tab of a view just opened on a branch, shown once it is registered (#385).
  const [openedView, setOpenedView] = useState<string | null>(null);
  useEffect(() => {
    if (openedView !== null) {
      contract.openTab(openedView);
      setOpenedView(null);
    }
  }, [contract, openedView]);

  // Before the first opening there is no branch to ask about; the dialog is not shown then.
  const askAboutChanges = useDialogFor<string | undefined>({
    id: SWITCH_CHANGES_DIALOG,
    title: "Du hast Änderungen, die nicht committet sind",
    component: (name) =>
      name === undefined ? (
        <></>
      ) : (
        <SwitchChangesDialog
          branch={name}
          onCommit={() => openModelCommit(() => void switchNow(name))}
          onDiscard={() => trySwitch(name, { kind: "discard" })}
        />
      ),
  });

  async function deleteBranch(name: string) {
    setRefusal(null);
    const result = await backend.deleteBranch(name);
    if (result.status === "ok") {
      set(result.data);
      deletionListeners.forEach((listener) => listener(name));
      // No state comes with it, and others show the branches too.
      outdate(["repository"]);
    } else {
      setRefusal(result.error.message);
    }
  }

  const askAboutDeleting = useDialogFor<{ name: string; commits: number } | undefined>({
    id: DELETE_BRANCH_DIALOG,
    title: "Branch löschen",
    component: (target) =>
      target === undefined ? (
        <></>
      ) : (
        <DeleteBranchDialog
          name={target.name}
          commits={target.commits}
          onDelete={() => deleteBranch(target.name)}
        />
      ),
  });

  /** „Löschen“: at once, or after the question if commits would be lost. */
  async function tryDelete(name: string) {
    setRefusal(null);
    const unmerged = await backend.unmergedCommits(name);
    if (unmerged.status !== "ok") {
      setRefusal(unmerged.error.message);
    } else if (unmerged.data > 0) {
      askAboutDeleting({ name, commits: unmerged.data });
    } else {
      await deleteBranch(name);
    }
  }

  async function mergeIntoCurrent(source: string) {
    setRefusal(null);
    setNotice(null);
    // On `main` with its Upstream „In main mergen“ fetches, merges and pushes (#464).
    if (current?.name === MAIN_BRANCH && current.upstream !== undefined && current.upstream !== null) {
      await mergeIntoMain(source);
      return;
    }
    const result = await backend.mergeStart(source);
    if (result.status === "ok") {
      onMergeStarted(result.data);
    } else {
      setRefusal(result.error.message);
    }
    await reloadMigrated();
  }

  /**
   * A merge migrates a branch from before the ID system first (#682), also if it is refused
   * afterwards and without a question that stands: the project and what shows a branch load anew
   * with the new IDs after every answer.
   */
  async function reloadMigrated() {
    const state = await backend.projectState();
    if (state.status === "ok") {
      onChanged(state.data);
    }
  }

  /** „Branch aktualisieren“ (#459): the merge of `main` (with a Remote `origin/main`) into the current branch. */
  async function updateCurrent() {
    setRefusal(null);
    const result = await backend.updateBranch();
    if (result.status === "ok") {
      onMergeStarted(result.data);
    } else {
      setRefusal(result.error.message);
    }
    await reloadMigrated();
  }

  /**
   * „In main mergen“ with GitHub (#464): fetches `main` („Holen läuft…“) and brings it up to
   * `origin/main` before the merge starts; with commits of its own that are not pushed the Pull
   * starts first, and a notice says so; its own objects that moved up go with the merge to
   * `onMergeStarted` (#463). The project loads anew, as `main` may have moved.
   */
  async function mergeIntoMain(source: string) {
    setNotice(FETCHING);
    const result = await backend.mergeIntoMainStart(source);
    setNotice(null);
    if (result.status !== "ok") {
      setRefusal(result.error.message);
      return;
    }
    const started = result.data;
    if (started.kind === "finished") {
      onChanged(started.project);
      return;
    }
    if (started.kind === "pulling") {
      onMergeStarted(started.merge, started.moved);
      setNotice(PULL_FIRST);
    } else {
      onMergeStarted(started.merge);
    }
    const state = await backend.projectState();
    if (state.status === "ok") {
      onChanged(state.data);
    }
  }

  const current =
    loaded.kind === "loaded" ? loaded.branches.find((branch) => branch.current) : undefined;
  // How far the current branch is ahead of and behind its Upstream (#405), e.g. „↑2 ↓1“.
  const sync = syncText(current);
  const syncId = useId();

  // The list folded out under the button.
  const [open, setOpen] = useState(false);
  const bar = useRef<HTMLDivElement>(null);
  const button = useRef<HTMLButtonElement>(null);
  useEffect(() => {
    const unfold = () => setOpen(true);
    listOpeners.add(unfold);
    return () => void listOpeners.delete(unfold);
  }, []);
  const fold = useCallback(() => setOpen(false), []);
  // A pointer beside the button and the list folds it in; the context menu of a branch stands
  // in it, so it counts as part of it.
  useDismiss(open, bar, fold, { escape: false });

  function choose(branch: ModelBranch) {
    if (locked !== null && !branch.current) {
      return;
    }
    setOpen(false);
    if (branch.current) {
      button.current?.focus();
    } else {
      afterSwitch.current = null;
      void switchTo(branch.name);
    }
  }

  return (
    <div ref={bar} className="git-branch-bar">
      {loaded.kind === "failed" ? <p className="git-message">{loaded.message}</p> : null}
      {loaded.kind === "loaded" ? (
        <button
          ref={button}
          type="button"
          className="git-branch-button"
          aria-label={`Aktueller Branch: ${current?.name ?? "keiner"}`}
          aria-describedby={sync === "" ? undefined : syncId}
          title="Branch wechseln"
          aria-haspopup="listbox"
          aria-expanded={open}
          onClick={() => setOpen((shown) => !shown)}
        >
          <Icon name="git" size={14} />
          <span className="git-branch-name">{current?.name ?? "kein Branch"}</span>
          {sync === "" ? null : (
            <span id={syncId} className="git-branch-sync">
              {sync}
            </span>
          )}
          <span className="git-branch-chevron" aria-hidden="true">
            ▾
          </span>
        </button>
      ) : null}
      {open && loaded.kind === "loaded" ? (
        <BranchList
          branches={loaded.branches}
          locked={locked}
          onChoose={choose}
          onMenu={(x, y, branch) => setMenu({ x, y, branch })}
          onFold={() => {
            setOpen(false);
            button.current?.focus();
          }}
        />
      ) : null}
      {notice === null ? null : (
        <p className="git-message git-progress" role="status">
          {notice}
        </p>
      )}
      {refusal === null ? null : (
        <p className="git-message git-refusal" role="alert">
          {refusal}
        </p>
      )}
      {menu === null ? null : (
        <ContextMenu
          x={menu.x}
          y={menu.y}
          label={`Branch ${menu.branch.name}`}
          items={[
            {
              id: "view",
              label: "View auf Branch öffnen",
              disabled: menu.branch.commitId === null || menu.branch.remoteOnly === true,
              run: () => {
                setOpen(false);
                setOpenedView(onOpenView(menu.branch.name));
              },
            },
            {
              id: "merge",
              changesProject: true,
              label: `In ${current?.name ?? "den aktuellen Branch"} mergen`,
              disabled: menu.branch.current || menu.branch.remoteOnly === true,
              run: () => {
                setOpen(false);
                void mergeIntoCurrent(menu.branch.name);
              },
            },
            {
              id: "update",
              changesProject: true,
              label: "Branch aktualisieren",
              // The current branch takes `main` in (#459); `main` itself has nothing to take.
              disabled: !menu.branch.current || menu.branch.name === MAIN_BRANCH,
              run: () => {
                setOpen(false);
                void updateCurrent();
              },
            },
            {
              id: "delete",
              changesProject: true,
              label: "Löschen",
              disabled:
                menu.branch.current ||
                menu.branch.name === MAIN_BRANCH ||
                menu.branch.remoteOnly === true,
              run: () => {
                setOpen(false);
                void tryDelete(menu.branch.name);
              },
            },
            {
              id: "code",
              changesProject: true,
              label: "Kürzel ändern…",
              // Only the current branch changes its code, and `main` has none (#455).
              disabled: !menu.branch.current || menu.branch.name === MAIN_BRANCH,
              run: () => {
                setOpen(false);
                askForCode(menu.branch);
              },
            },
          ]}
          onClose={() => setMenu(null)}
        />
      )}
    </div>
  );
}

/** „↑<ahead> ↓<behind>“ of `branch` against its Upstream, each only if it is not 0. */
function syncText(branch: ModelBranch | undefined): string {
  const upstream = branch?.upstream;
  if (upstream === undefined || upstream === null) {
    return "";
  }
  return [
    upstream.ahead > 0 ? `↑${upstream.ahead}` : null,
    upstream.behind > 0 ? `↓${upstream.behind}` : null,
  ]
    .filter((part) => part !== null)
    .join(" ");
}

/**
 * The list of the branch button (#376, #427), like the Quick Pick of VS Code: `branches` to
 * switch to, the current one marked; a new branch is made by the button „Neuer Branch…“. It
 * takes the focus, on the current branch at first; the arrow keys, Home and End move through
 * it, Enter or Space or a click choose (`onChoose`), Escape folds it in (`onFold`), and the
 * context menu of a branch
 * (right click, the menu key or Shift+F10) goes to `onMenu` with the point to open it at.
 * Every key stays in the list, so no shortcut of a view acts on it. With `locked` the branches
 * to switch to are greyed out, with it as the reason.
 */
function BranchList({
  branches,
  locked,
  onChoose,
  onMenu,
  onFold,
}: {
  branches: readonly ModelBranch[];
  locked: string | null;
  onChoose: (branch: ModelBranch) => void;
  onMenu: (x: number, y: number, branch: ModelBranch) => void;
  onFold: () => void;
}) {
  const listId = useId();
  const list = useRef<HTMLUListElement>(null);
  const entries = branches;
  // The entry the keyboard is on: the current branch at first, the first one without one.
  const [active, setActive] = useState(() => Math.max(0, branches.findIndex((branch) => branch.current)));
  const optionId = (index: number) => `${listId}-${index}`;

  useEffect(() => {
    list.current?.focus();
  }, []);

  useEffect(() => {
    // jsdom has no scrolling.
    document.getElementById(`${listId}-${active}`)?.scrollIntoView?.({ block: "nearest" });
  }, [listId, active]);

  /** The context menu of the entry `index` below it, if it is a branch. */
  function menuAt(index: number) {
    const branch = entries[index];
    const option = document.getElementById(optionId(index));
    if (branch !== undefined && option !== null) {
      const place = option.getBoundingClientRect();
      onMenu(place.left, place.bottom, branch);
    }
  }

  function onKeyDown(event: KeyboardEvent) {
    event.stopPropagation();
    const last = entries.length - 1;
    const moves: Readonly<Record<string, number>> = {
      ArrowDown: Math.min(active + 1, last),
      ArrowUp: Math.max(active - 1, 0),
      Home: 0,
      End: last,
    };
    if (event.key in moves) {
      setActive(moves[event.key]);
    } else if (event.key === "Enter" || event.key === " ") {
      const entry = entries[active];
      if (entry !== undefined) {
        onChoose(entry);
      }
    } else if (event.key === "Escape") {
      onFold();
    } else if (event.key === "ContextMenu" || (event.key === "F10" && event.shiftKey)) {
      menuAt(active);
    } else {
      // Tab moves the focus on as ever.
      return;
    }
    event.preventDefault();
  }

  return (
    <ul
      ref={list}
      className="git-branch-list popup"
      role="listbox"
      aria-label="Branches"
      tabIndex={-1}
      aria-activedescendant={optionId(active)}
      onKeyDown={onKeyDown}
    >
      {entries.map((branch, index) => (
        <li
          key={branch.name}
          id={optionId(index)}
          role="option"
          aria-selected={index === active}
          aria-current={branch.current ? "true" : undefined}
          aria-disabled={locked !== null && !branch.current ? "true" : undefined}
          title={locked !== null && !branch.current ? locked : undefined}
          className={index === active ? "git-branch-option active" : "git-branch-option"}
          onPointerMove={() => setActive(index)}
          onClick={() => onChoose(branch)}
          onContextMenu={(event) => {
            event.preventDefault();
            setActive(index);
            onMenu(event.clientX, event.clientY, branch);
          }}
        >
          {branch.name}
          {branch.branchCode === undefined || branch.branchCode === null ? null : (
            <>
              {" "}
              <span
                className="git-branch-code"
                title={`Kürzel ${branch.branchCode}`}
                aria-hidden="true"
              >
                {branch.branchCode}
              </span>
            </>
          )}
          {branch.remoteOnly === true ? (
            <>
              {" "}
              <span className="git-branch-remote-only">nur auf dem Remote</span>
            </>
          ) : null}
        </li>
      ))}
    </ul>
  );
}

/** What {@link SwitchChangesDialog} asks, what it warns of and what its button „Verwerfen …“ says. */
export interface ChangesQuestion {
  readonly question: string;
  readonly warning: string;
  readonly discard: string;
}

/**
 * The dialog {@link SWITCH_CHANGES_DIALOG} before a switch to `branch` that Working Changes
 * block (#361): „Erst committen…“ (`onCommit`: the dialog gives way to „Model Commit“, which
 * switches after the commit), „Verwerfen und wechseln“, which asks once more what is lost, and
 * „Abbrechen“. The second question has „Verwerfen“ (`onDiscard` switches and drops the
 * changes; it answers with the core's message if that did not work, which stays in the
 * dialog) and „Zurück“; `onDiscarded` is called once the dialog has closed after it. Registered
 * under another id `dialog`, it asks the same before „Branch hier anlegen“ (#354), with other
 * `texts` before a Pull (#406).
 */
export function SwitchChangesDialog({
  branch,
  onCommit,
  onDiscard,
  onDiscarded,
  dialog = SWITCH_CHANGES_DIALOG,
  texts = {
    question: `Zu „${branch}“ wechseln? Die Änderungen im Projekt lassen sich committen oder verwerfen.`,
    warning: `Alle Änderungen seit dem letzten Commit gehen verloren, auch neue Dateien. Wirklich verwerfen und zu „${branch}“ wechseln?`,
    discard: "Verwerfen und wechseln",
  },
}: {
  branch: string;
  onCommit: () => void;
  onDiscard: () => Promise<string | null>;
  onDiscarded?: () => void;
  dialog?: string;
  texts?: ChangesQuestion;
}) {
  const contract = useLayoutContract();
  const [confirming, setConfirming] = useState(false);
  const [refusal, setRefusal] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  async function discard() {
    setBusy(true);
    setRefusal(null);
    try {
      const message = await onDiscard();
      if (message === null) {
        contract.closeDialog(dialog);
        onDiscarded?.();
      } else {
        setRefusal(message);
      }
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className="dialog-ask">
      <p>{confirming ? texts.warning : texts.question}</p>
      {refusal === null ? null : (
        <p className="dialog-refusal" role="alert">
          {refusal}
        </p>
      )}
      <div className="dialog-buttons">
        {confirming ? (
          <>
            <LockableButton
              type="button"
              className="btn primary"
              disabled={busy}
              onClick={() => void discard()}
            >
              Verwerfen
            </LockableButton>
            <button type="button" className="btn" onClick={() => setConfirming(false)}>
              Zurück
            </button>
          </>
        ) : (
          <>
            <LockableButton type="button" className="btn primary" onClick={onCommit}>
              Erst committen…
            </LockableButton>
            <button type="button" className="btn" onClick={() => setConfirming(true)}>
              {texts.discard}
            </button>
            <button
              type="button"
              className="btn"
              onClick={() => contract.closeDialog(dialog)}
            >
              Abbrechen
            </button>
          </>
        )}
      </div>
    </div>
  );
}

/**
 * The dialog {@link DELETE_BRANCH_DIALOG} before the branch `name` is deleted although
 * `commits` of its commits stand in no other branch (#361): the question with „Löschen“
 * (`onDelete`) and „Abbrechen“.
 */
function DeleteBranchDialog({
  name,
  commits,
  onDelete,
}: {
  name: string;
  commits: number;
  onDelete: () => Promise<void>;
}) {
  const contract = useLayoutContract();
  return (
    <div className="dialog-ask">
      <p>
        {commits === 1
          ? `${name} hat 1 Commit, der sonst nirgends steht. Trotzdem löschen?`
          : `${name} hat ${commits} Commits, die sonst nirgends stehen. Trotzdem löschen?`}
      </p>
      <div className="dialog-buttons">
        <LockableButton
          type="button"
          className="btn primary"
          onClick={() => {
            contract.closeDialog(DELETE_BRANCH_DIALOG);
            void onDelete();
          }}
        >
          Löschen
        </LockableButton>
        <button
          type="button"
          className="btn"
          onClick={() => contract.closeDialog(DELETE_BRANCH_DIALOG)}
        >
          Abbrechen
        </button>
      </div>
    </div>
  );
}

/**
 * The Branch Code of a branch in a dialog (#455): the text of the field and why the core does
 * not take it. `follow` makes the code follow the suggestion for `name` until the field is
 * changed by hand; the check asks the core for every code (`ownBranch` may keep its own).
 * `ready` says whether the code is checked and fits.
 */
function useBranchCode({
  initial,
  follow,
  name,
  ownBranch,
}: {
  initial: string;
  follow: boolean;
  name: string;
  ownBranch: string | null;
}) {
  const backend = useBackend();
  const [code, setCode] = useState(initial);
  const [edited, setEdited] = useState(!follow);
  // What the core said about the code in `checked`: `null` fits.
  const [verdict, setVerdict] = useState<{ code: string; problem: string | null } | null>(null);
  // Whether the Fetch at the opening is over: with a Remote, its branches have codes, too.
  const [fetched, setFetched] = useState(false);

  useEffect(() => {
    if (!follow) {
      return;
    }
    let alive = true;
    void (async () => {
      const remote = await backend.remote();
      if (remote.status === "ok" && remote.data !== null) {
        // Without a network only what is known locally counts.
        await backend.fetchRemote().catch(() => undefined);
      }
      if (alive) {
        setFetched(true);
      }
    })();
    return () => {
      alive = false;
    };
  }, [backend, follow]);

  useEffect(() => {
    if (edited || !fetched) {
      return;
    }
    if (name === "") {
      setCode("");
      return;
    }
    let alive = true;
    void backend.suggestBranchCode(name).then((result) => {
      if (alive && result.status === "ok") {
        setCode(result.data.code);
      }
    });
    return () => {
      alive = false;
    };
  }, [backend, name, edited, fetched]);

  useEffect(() => {
    if (code === "" && !edited) {
      return;
    }
    let alive = true;
    void backend.checkBranchCode(code, ownBranch).then((result) => {
      if (alive && result.status === "ok") {
        setVerdict({ code, problem: result.data });
      }
    });
    return () => {
      alive = false;
    };
  }, [backend, code, edited, ownBranch, fetched]);

  const checked = verdict !== null && verdict.code === code;
  return {
    code,
    change: (value: string) => {
      setEdited(true);
      setCode(value);
    },
    problem: checked ? verdict.problem : null,
    ready: checked && verdict.problem === null && code !== "",
  };
}

/** The field „Kürzel“ with the core's message under it (#455). */
function BranchCodeField({
  code,
  onChange,
  problem,
}: {
  code: string;
  onChange: (code: string) => void;
  problem: string | null;
}) {
  return (
    <>
      <label className="field">
        <span className="field-label">Kürzel</span>
        <input
          className="field-input"
          type="text"
          value={code}
          aria-invalid={problem === null ? undefined : "true"}
          onChange={(event) => onChange(event.target.value)}
        />
      </label>
      {problem === null ? null : (
        <p className="dialog-refusal" role="status">
          {problem}
        </p>
      )}
    </>
  );
}

/**
 * The dialog „Neuer Branch“, registered as {@link NEW_BRANCH_DIALOG}: a field for the name, a
 * field „Kürzel“ (#455) with the Branch Code the core suggests for the name, which follows the
 * name until the field is changed by hand, „Anlegen“ (greyed out without a name and while the
 * code does not fit, with the core's message under the field) and „Abbrechen“. With a Remote
 * the dialog fetches when it opens, so the codes of the branches there count. „Anlegen“
 * creates the branch from the current state through the backend; it becomes the current one,
 * with the Working Changes. Once it is created, the dialog closes and hands the branches to
 * `onCreated`. When the core creates none (a name against the rules of Git, one that exists, no
 * Model Commit yet), the dialog stays open and shows the core's message.
 *
 * With `createAt` it is the dialog „Branch hier anlegen“ (#362) under the id `dialog`:
 * `createAt` makes the branch with the name and the code and answers with the core's message
 * if it did not, `null` once it is done (#354: the branch at a commit of the history becomes
 * the current one).
 */
export function NewBranchDialog({
  onCreated,
  dialog = NEW_BRANCH_DIALOG,
  createAt,
}: {
  onCreated?: (branches: readonly ModelBranch[]) => void;
  dialog?: string;
  createAt?: (name: string, code: string) => Promise<string | null>;
}) {
  const backend = useBackend();
  const contract = useLayoutContract();
  const [name, setName] = useState("");
  const branchCode = useBranchCode({ initial: "", follow: true, name, ownBranch: null });
  // Why the core created no branch, until the next try.
  const [refusal, setRefusal] = useState<string | null>(null);
  // While the core creates it.
  const [busy, setBusy] = useState(false);
  const canCreate = name !== "" && branchCode.ready && !busy;

  async function create(event: FormEvent) {
    event.preventDefault();
    if (!canCreate) {
      return;
    }
    setBusy(true);
    setRefusal(null);
    try {
      if (createAt !== undefined) {
        const message = await createAt(name, branchCode.code);
        if (message === null) {
          contract.closeDialog(dialog);
        } else {
          setRefusal(message);
        }
        return;
      }
      const result = await backend.createBranch(name, branchCode.code);
      if (result.status === "ok") {
        onCreated?.(result.data);
        contract.closeDialog(dialog);
        return;
      }
      setRefusal(result.error.message);
    } finally {
      setBusy(false);
    }
  }

  return (
    <form className="dialog-form" onSubmit={(event) => void create(event)}>
      <label className="field">
        <span className="field-label">Name</span>
        <input
          className="field-input"
          type="text"
          value={name}
          aria-invalid={refusal === null ? undefined : "true"}
          onChange={(event) => setName(event.target.value)}
        />
      </label>
      <BranchCodeField
        code={branchCode.code}
        onChange={branchCode.change}
        problem={branchCode.problem}
      />
      {refusal === null ? null : (
        <p className="dialog-refusal" role="alert">
          {refusal}
        </p>
      )}
      <div className="dialog-buttons">
        <LockableButton type="submit" className="btn primary" disabled={!canCreate}>
          Anlegen
        </LockableButton>
        <button
          type="button"
          className="btn"
          onClick={() => contract.closeDialog(dialog)}
        >
          Abbrechen
        </button>
      </div>
    </form>
  );
}

/**
 * The dialog {@link CHANGE_BRANCH_CODE_DIALOG} „Kürzel ändern“ of the current branch (#455): the
 * field with its code, „Ändern“ (greyed out while the code is unchanged or does not fit) and
 * „Abbrechen“. The core makes a commit of it; the Branch IDs that exist stay. Its answer, the
 * branches, goes to `onChanged`.
 */
function ChangeBranchCodeDialog({
  branch,
  onChanged,
}: {
  branch: ModelBranch;
  onChanged: (branches: readonly ModelBranch[]) => void;
}) {
  const backend = useBackend();
  const contract = useLayoutContract();
  const branchCode = useBranchCode({
    initial: branch.branchCode ?? "",
    follow: false,
    name: branch.name,
    ownBranch: branch.name,
  });
  const [refusal, setRefusal] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const canChange = branchCode.ready && branchCode.code !== branch.branchCode && !busy;

  async function change(event: FormEvent) {
    event.preventDefault();
    if (!canChange) {
      return;
    }
    setBusy(true);
    setRefusal(null);
    try {
      const result = await backend.setBranchCode(branch.name, branchCode.code);
      if (result.status === "ok") {
        onChanged(result.data);
        contract.closeDialog(CHANGE_BRANCH_CODE_DIALOG);
        return;
      }
      setRefusal(result.error.message);
    } finally {
      setBusy(false);
    }
  }

  return (
    <form className="dialog-form" onSubmit={(event) => void change(event)}>
      <p>{`Kürzel von ${branch.name}`}</p>
      <BranchCodeField
        code={branchCode.code}
        onChange={branchCode.change}
        problem={branchCode.problem}
      />
      {refusal === null ? null : (
        <p className="dialog-refusal" role="alert">
          {refusal}
        </p>
      )}
      <div className="dialog-buttons">
        <LockableButton type="submit" className="btn primary" disabled={!canChange}>
          Ändern
        </LockableButton>
        <button
          type="button"
          className="btn"
          onClick={() => contract.closeDialog(CHANGE_BRANCH_CODE_DIALOG)}
        >
          Abbrechen
        </button>
      </div>
    </form>
  );
}

/**
 * The current branch in the status bar (#360): a button with its name that shows the panel
 * „Git“ (`panel`) with the list of its branch button folded out (#376), the same list. It
 * loads anew whenever the branches may have changed; without a current branch (a repository on no
 * branch) or before the answer it shows nothing.
 */
export function CurrentBranchButton({ panel }: { panel: string }) {
  const contract = useLayoutContract();
  const { loaded } = useBranches();
  const current =
    loaded.kind === "loaded" ? loaded.branches.find((branch) => branch.current) : undefined;
  if (current === undefined) {
    return null;
  }
  return (
    <button
      type="button"
      className="statusbar-branch"
      aria-label={`Branch ${current.name}`}
      title="Branch wechseln"
      onClick={() => {
        contract.showPanel(panel);
        // Once the panel has put the focus on its first button, the list takes it.
        setTimeout(openBranchList);
      }}
    >
      {current.name}
    </button>
  );
}
