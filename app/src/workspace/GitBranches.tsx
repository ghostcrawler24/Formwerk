import { useEffect, useState, type FormEvent } from "react";

import type { ModelBranch, ProjectState } from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import { useDialog, useLayoutContract } from "../layout/contract";
import { ContextMenu } from "./ContextMenu";

/** The id of the dialog „Neuer Branch“ with the layout contract. */
export const NEW_BRANCH_DIALOG = "new-branch";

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
 * the plans, 3D and every panel show it. When the core does not switch (Working Changes, …),
 * its message stands in the part until the next try.
 */
export function GitBranches({
  project,
  onChanged,
}: {
  project: ProjectState;
  onChanged: (state: ProjectState) => void;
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
  useDialog({
    id: NEW_BRANCH_DIALOG,
    title: "Neuer Branch",
    component: <NewBranchDialog onCreated={created} />,
  });

  async function switchTo(name: string) {
    setRefusal(null);
    const result = await backend.switchBranch(name);
    if (result.status === "ok") {
      onChanged(result.data);
    } else {
      setRefusal(result.error.message);
    }
  }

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
          ]}
          onClose={() => setMenu(null)}
        />
      )}
    </>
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
 * With `commit` (the ID of a commit of the history, #362) it is the dialog „Branch hier
 * anlegen“ under the id `dialog`: the branch starts at that commit, and the current branch
 * stays the current one.
 */
export function NewBranchDialog({
  onCreated,
  dialog = NEW_BRANCH_DIALOG,
  commit,
}: {
  onCreated: (branches: readonly ModelBranch[]) => void;
  dialog?: string;
  commit?: string;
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
      const result =
        commit === undefined
          ? await backend.createBranch(name)
          : await backend.createBranchAt(name, commit);
      if (result.status === "ok") {
        onCreated(result.data);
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
