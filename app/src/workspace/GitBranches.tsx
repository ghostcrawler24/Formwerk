import { useEffect, useRef, useState, type FormEvent } from "react";

import type {
  MergeState,
  ModelBranch,
  ProjectState,
  SwitchChoice,
} from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import { useDialog, useDialogFor, useLayoutContract } from "../layout/contract";
import { ContextMenu } from "./ContextMenu";
import { useOpenModelCommit } from "./ModelCommitDialog";
import { MERGE_TAB } from "./MergeTab";

/** The id of the dialog „Neuer Branch“ with the layout contract. */
export const NEW_BRANCH_DIALOG = "new-branch";

/** The id of the dialog „Du hast Änderungen, die nicht committet sind“ (#361). */
export const SWITCH_CHANGES_DIALOG = "switch-with-changes";

/** The id of the dialog „Branch löschen“ (#361). */
export const DELETE_BRANCH_DIALOG = "delete-branch";

/** The branch that is never deleted, as in the core. */
const MAIN_BRANCH = "main";

/** What a list of branches shows: nothing yet, the core's message, or the branches. */
type Loaded =
  | { readonly kind: "loading" }
  | { readonly kind: "failed"; readonly message: string }
  | { readonly kind: "loaded"; readonly branches: readonly ModelBranch[] };

/**
 * The Model Branches of the open project, loaded anew with every new `project` (so after
 * every change and every switch), and `set` to put the answer of „Neuer Branch“ in their
 * place.
 */
function useBranches(project: ProjectState) {
  const backend = useBackend();
  const [loaded, setLoaded] = useState<Loaded>({ kind: "loading" });
  useEffect(() => {
    // Only the answer for the newest state counts.
    let current = true;
    void backend.branches().then((result) => {
      if (current) {
        setLoaded(
          result.status === "ok"
            ? { kind: "loaded", branches: result.data }
            : { kind: "failed", message: result.error.message },
        );
      }
    });
    return () => {
      current = false;
    };
  }, [backend, project]);
  const set = (branches: readonly ModelBranch[]) => setLoaded({ kind: "loaded", branches });
  return { loaded, set };
}

/**
 * The part „Branches“ of the panel „Git“ (#360): the Model Branches of the project by name,
 * the current one marked (`aria-current`). „Neuer Branch…“ opens the dialog
 * {@link NEW_BRANCH_DIALOG}, which creates one from the current state; it becomes the current
 * one. The context menu of a branch offers „Wechseln“ (greyed out for the current one): the
 * core loads the project from the other branch, which `onChanged` hands to the workspace, so
 * the plans, 3D and every panel show it. Working Changes do not block it for good (#361): the
 * dialog {@link SWITCH_CHANGES_DIALOG} asks what to do with them, „Erst committen…“ (the dialog
 * „Model Commit“, then the switch), „Verwerfen und wechseln“ (after one more question) or
 * „Abbrechen“. When the core does not switch for another reason, its message stands in the
 * part until the next try. „Löschen“ (greyed out for the current branch and for `main`) deletes
 * a branch; if it has commits that stand in no other branch, the dialog
 * {@link DELETE_BRANCH_DIALOG} asks first.
 *
 * „In <aktuell> mergen“ (#363, greyed out for the current branch) starts the merge of the
 * branch into the current one: its state goes to `onMergeStarted`, which registers the tab
 * {@link MERGE_TAB}, and the part shows that tab. A merge the core refuses (Working Changes,
 * nothing to merge, …) shows its message here instead.
 */
export function GitBranches({
  project,
  onChanged,
  onMergeStarted,
}: {
  project: ProjectState;
  onChanged: (state: ProjectState) => void;
  onMergeStarted: (merge: MergeState) => void;
}) {
  const backend = useBackend();
  const contract = useLayoutContract();
  const { loaded, set } = useBranches(project);
  // A new branch changes no file; the state of the project anew lets everything that shows
  // the current branch, like the status bar, load it again.
  const created = (branches: readonly ModelBranch[]) => {
    set(branches);
    void backend.projectState().then((result) => {
      if (result.status === "ok") {
        onChanged(result.data);
      }
    });
  };
  const [menu, setMenu] = useState<{ x: number; y: number; branch: ModelBranch } | null>(null);
  // Why the core did not switch, until the next try.
  const [refusal, setRefusal] = useState<string | null>(null);
  // Each merge started shows its tab once it is registered, after the render that registers it.
  const [mergesStarted, setMergesStarted] = useState(0);
  const tabsShown = useRef(0);
  useEffect(() => {
    if (mergesStarted > tabsShown.current) {
      tabsShown.current = mergesStarted;
      contract.openTab(MERGE_TAB);
    }
  }, [contract, mergesStarted]);
  useDialog({
    id: NEW_BRANCH_DIALOG,
    title: "Neuer Branch",
    component: <NewBranchDialog onCreated={created} />,
  });

  const openModelCommit = useOpenModelCommit();

  /**
   * Switches to `name`, with `choice` for Working Changes; `null` is the answer „nothing
   * yet“: if Working Changes block it, the dialog asks. Returns the core's message if the
   * switch did not take place for another reason, and `null` otherwise.
   */
  async function trySwitch(name: string, choice: SwitchChoice | null): Promise<string | null> {
    const result = await backend.switchBranch(name, choice);
    if (result.status === "ok") {
      onChanged(result.data);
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

  async function switchTo(name: string) {
    setRefusal(null);
    setRefusal(await trySwitch(name, null));
  }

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
          onCommit={() => openModelCommit(() => void switchTo(name))}
          onDiscard={() => trySwitch(name, { kind: "discard" })}
        />
      ),
  });

  async function deleteBranch(name: string) {
    setRefusal(null);
    const result = await backend.deleteBranch(name);
    if (result.status === "ok") {
      set(result.data);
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
    const result = await backend.mergeStart(source);
    if (result.status === "ok") {
      onMergeStarted(result.data);
      setMergesStarted((count) => count + 1);
    } else {
      setRefusal(result.error.message);
    }
  }

  const current =
    loaded.kind === "loaded" ? loaded.branches.find((branch) => branch.current) : undefined;

  return (
    <>
      {loaded.kind === "failed" ? <p className="git-message">{loaded.message}</p> : null}
      {loaded.kind === "loaded" ? (
        <ul className="git-branches" aria-label="Branches">
          {loaded.branches.map((branch) => (
            <li key={branch.name}>
              <button
                type="button"
                className="git-branch"
                aria-current={branch.current ? "true" : undefined}
                onContextMenu={(event) => {
                  event.preventDefault();
                  setMenu({ x: event.clientX, y: event.clientY, branch });
                }}
              >
                {branch.name}
              </button>
            </li>
          ))}
        </ul>
      ) : null}
      {refusal === null ? null : (
        <p className="git-message git-refusal" role="alert">
          {refusal}
        </p>
      )}
      <div className="git-actions">
        <button
          type="button"
          className="btn"
          onClick={() => contract.openDialog(NEW_BRANCH_DIALOG)}
        >
          Neuer Branch…
        </button>
      </div>
      {menu === null ? null : (
        <ContextMenu
          x={menu.x}
          y={menu.y}
          label={`Branch ${menu.branch.name}`}
          items={[
            {
              id: "switch",
              label: "Wechseln",
              disabled: menu.branch.current,
              run: () => void switchTo(menu.branch.name),
            },
            {
              id: "merge",
              label: `In ${current?.name ?? "den aktuellen Branch"} mergen`,
              disabled: menu.branch.current,
              run: () => void mergeIntoCurrent(menu.branch.name),
            },
            {
              id: "delete",
              label: "Löschen",
              disabled: menu.branch.current || menu.branch.name === MAIN_BRANCH,
              run: () => void tryDelete(menu.branch.name),
            },
          ]}
          onClose={() => setMenu(null)}
        />
      )}
    </>
  );
}

/**
 * The dialog {@link SWITCH_CHANGES_DIALOG} before a switch to `branch` that Working Changes
 * block (#361): „Erst committen…“ (`onCommit`: the dialog gives way to „Model Commit“, which
 * switches after the commit), „Verwerfen und wechseln“, which asks once more what is lost, and
 * „Abbrechen“. The second question has „Verwerfen“ (`onDiscard` switches and drops the
 * changes; it answers with the core's message if that did not work, which stays in the
 * dialog) and „Zurück“. Registered under another id `dialog`, it asks the same before „Branch
 * hier anlegen“ (#354).
 */
export function SwitchChangesDialog({
  branch,
  onCommit,
  onDiscard,
  dialog = SWITCH_CHANGES_DIALOG,
}: {
  branch: string;
  onCommit: () => void;
  onDiscard: () => Promise<string | null>;
  dialog?: string;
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
      } else {
        setRefusal(message);
      }
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className="dialog-ask">
      {confirming ? (
        <p>
          Alle Änderungen seit dem letzten Commit gehen verloren, auch neue Dateien. Wirklich
          verwerfen und zu „{branch}“ wechseln?
        </p>
      ) : (
        <p>
          Zu „{branch}“ wechseln? Die Änderungen im Projekt lassen sich committen oder verwerfen.
        </p>
      )}
      {refusal === null ? null : (
        <p className="dialog-refusal" role="alert">
          {refusal}
        </p>
      )}
      <div className="dialog-buttons">
        {confirming ? (
          <>
            <button
              type="button"
              className="btn primary"
              disabled={busy}
              onClick={() => void discard()}
            >
              Verwerfen
            </button>
            <button type="button" className="btn" onClick={() => setConfirming(false)}>
              Zurück
            </button>
          </>
        ) : (
          <>
            <button type="button" className="btn primary" onClick={onCommit}>
              Erst committen…
            </button>
            <button type="button" className="btn" onClick={() => setConfirming(true)}>
              Verwerfen und wechseln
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
        <button
          type="button"
          className="btn primary"
          onClick={() => {
            contract.closeDialog(DELETE_BRANCH_DIALOG);
            void onDelete();
          }}
        >
          Löschen
        </button>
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
 * The dialog „Neuer Branch“, registered as {@link NEW_BRANCH_DIALOG}: a field for the name,
 * „Anlegen“ (greyed out without a name) and „Abbrechen“. „Anlegen“ creates the branch from the
 * current state through the backend; it becomes the current one, with the Working Changes.
 * Once it is created, the dialog closes and hands the branches to `onCreated`. When the core
 * creates none (a name against the rules of Git, one that exists, no Model Commit yet), the
 * dialog stays open and shows the core's message.
 *
 * With `createAt` it is the dialog „Branch hier anlegen“ (#362) under the id `dialog`:
 * `createAt` makes the branch with the name and answers with the core's message if it did not,
 * `null` once it is done (#354: the branch at a commit of the history becomes the current one).
 */
export function NewBranchDialog({
  onCreated,
  dialog = NEW_BRANCH_DIALOG,
  createAt,
}: {
  onCreated?: (branches: readonly ModelBranch[]) => void;
  dialog?: string;
  createAt?: (name: string) => Promise<string | null>;
}) {
  const backend = useBackend();
  const contract = useLayoutContract();
  const [name, setName] = useState("");
  // Why the core created no branch, until the next try.
  const [refusal, setRefusal] = useState<string | null>(null);
  // While the core creates it.
  const [busy, setBusy] = useState(false);
  const canCreate = name !== "" && !busy;

  async function create(event: FormEvent) {
    event.preventDefault();
    if (!canCreate) {
      return;
    }
    setBusy(true);
    setRefusal(null);
    try {
      if (createAt !== undefined) {
        const message = await createAt(name);
        if (message === null) {
          contract.closeDialog(dialog);
        } else {
          setRefusal(message);
        }
        return;
      }
      const result = await backend.createBranch(name);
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
      {refusal === null ? null : (
        <p className="dialog-refusal" role="alert">
          {refusal}
        </p>
      )}
      <div className="dialog-buttons">
        <button type="submit" className="btn primary" disabled={!canCreate}>
          Anlegen
        </button>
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
 * The current branch in the status bar (#360): a button with its name that shows the panel
 * „Git“ (`panel`). It loads anew with every new `project`; without a current branch (a
 * repository on no branch) or before the answer it shows nothing.
 */
export function CurrentBranchButton({ project, panel }: { project: ProjectState; panel: string }) {
  const contract = useLayoutContract();
  const { loaded } = useBranches(project);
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
      title="Panel Git zeigen"
      onClick={() => contract.showPanel(panel)}
    >
      {current.name}
    </button>
  );
}
