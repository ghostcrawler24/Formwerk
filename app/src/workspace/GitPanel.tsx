import { memo, useEffect, useRef, useState } from "react";

import type {
  ErrorMessage,
  MergeState,
  ModelBranch,
  MovedId,
  ProjectRemote,
  ProjectState,
  Result,
  SwitchChoice,
} from "../backend/BackendClient";
import { useBackend, useLockReason } from "../backend/BackendContext";
import { useDialogFor, useLayoutContract } from "../layout/contract";
import { Separator } from "../layout/Separator";
import { useStoredSize } from "../layout/storedSize";
import { SymbolButton } from "../layout/SymbolButton";
import { useAnswerEffect, useProject } from "../project/ProjectContext";
import { useKeptState } from "../project/useKeptState";
import { useBranches } from "./Branches";
import { GitBranches, NEW_BRANCH_DIALOG, SwitchChangesDialog } from "./GitBranches";
import { GitHistory } from "./GitHistory";
import { GitRemote } from "./GitRemote";
import {
  ACCESS_EXPIRED,
  NOT_SIGNED_IN,
  SignInAgain,
  useOnGithubAccountChange,
  useStartGithubSignIn,
} from "./GithubAccount";
import { GitWorkingChanges } from "./GitWorkingChanges";
import { useOpenModelCommit } from "./ModelCommitDialog";
import { MovedBand, arrivedText, movedText } from "./MovedBand";
import type { SelectionTargets } from "./SelectionTarget";
import "./GitPanel.css";

/** The id of the panel „Git“ in the layout contract. */
export const GIT_PANEL = "git";

/** Title of the panel „Git“. */
export const GIT_TITLE = "Git";

/**
 * The tab of the left side with the panel „Git“ (#357); the other panels of the left side,
 * like „Ebenen“, stand in the tab „Panels“.
 */
export const GIT_TAB = "Git";

/** The height of the history at first and its least height, in px (#376). */
const HISTORY_HEIGHT = 240;
const HISTORY_MIN_HEIGHT = 60;

/** What stays above the history at the least when the separator is dragged up, in px. */
const ABOVE_HISTORY_MIN_HEIGHT = 160;

/** The core's message for Push or Fetch without a Remote, the reason the icons are greyed out. */
const NO_REMOTE = "Das Projekt ist mit keinem Remote verbunden.";

/** The core's message for Pull of `branch` without an Upstream (#406), the reason it is greyed out. */
function noUpstream(branch: string): string {
  return `Den Branch „${branch}“ gibt es auf GitHub noch nicht: Erst Push, dann Pull.`;
}

/** The dialog before a Pull that Working Changes block (#406). */
export const PULL_CHANGES_DIALOG = "pull-with-changes";

/** A call to the Remote (#405) and the text of its progress. */
const EXCHANGES = {
  connect: "Verbinden läuft…",
  fetch: "Fetch läuft…",
  pull: "Pull läuft…",
  push: "Push läuft…",
} as const;

type Exchange = keyof typeof EXCHANGES;

/**
 * The panel „Git“ (#357, #376) at the left, in its own tab, built like „Source Control“ of
 * VS Code: at the top the branch button ({@link GitBranches}, #360), then the Working Changes
 * with the commit form and the section „Changes“ ({@link GitWorkingChanges}, #374), and below
 * a separator the section „Verlauf“, the history as a graph ({@link GitHistory}, #362). The
 * head of the history folds it in and out and has the icons „Aktualisieren“, which loads the
 * Working Changes, the branches and the history anew, and „Neuer Branch…“. Dragging the
 * separator (or its arrow keys) makes the history higher or lower; the height stays over a
 * restart ({@link useStoredSize}).
 *
 * The Remote (#405) stands under the branch button ({@link GitRemote}): without one the
 * section „Mit Remote verbinden“, with one its address. Signed in at GitHub, the section „Mit
 * GitHub verbinden“ (#410) creates a repository under the account or takes an empty one of
 * its list; signed out, „Mit GitHub anmelden“ starts the sign-in in its dialog. A Remote on
 * GitHub shows the name of the repository as a link to its page. The head of the history has the
 * icons „Fetch“ and „Push“ before „Aktualisieren“, greyed out with the reason without a
 * Remote. Connecting, Fetch and Push go to the Remote outside the lock of the core, so the
 * user goes on drawing; meanwhile both icons are greyed out, the one running turns, and a
 * line says what runs. Afterwards every part loads anew (↑/↓ at the branch button,
 * `origin/<Branch>` in the history); a refusal of the core stands under the head instead,
 * with „Mit GitHub anmelden“ beside it when GitHub no longer takes the token (Story 7).
 *
 * Between them, „Pull“ (#406) brings the commits of the Upstream into the current branch:
 * without commits of its own the branch fast-forwards, and the new state goes to `onChanged`
 * as after a switch; otherwise the merge of `origin/<Branch>` starts and goes to
 * `onMergeStarted`. Working Changes block it as they block a merge: the dialog
 * {@link PULL_CHANGES_DIALOG} asks „Erst committen…“ or „Verwerfen und pullen“. Without a
 * Remote or an Upstream of the current branch it is greyed out with the reason. A Pull on `main`
 * in which the own, not pushed objects moved up to the next free numbers (#463), also the Pull
 * that „In main mergen“ runs first (#464), shows the band {@link MovedBand} at the top of the
 * panel until it is closed, and so do the ones the finish of „In main mergen“ gives
 * (`movedInMerge`). The same band names the objects that got a Main ID when the project was
 * opened (#544, `arrivedInMain` of the state).
 *
 * The Working Changes come with every state of the open project (#629), also after a Model Commit;
 * the Remote, the branches and the history load anew only when the repository may have changed
 * (`useAnswerEffect`), so a change of the model asks the core for nothing. The panel renders only
 * when its part of the state changed. `targets` is where a click on a component selects it,
 * `onChanged` takes the state of the project after a switch of branch, `onMergeStarted` the
 * state of a merge started from the branches (#363), `onOpenView` a branch to open a view on
 * (#385), see {@link GitBranches}, `onCompare` a commit of the history to compare with (#394),
 * see {@link GitHistory}.
 */
export const GitPanel = memo(function GitPanel({
  targets,
  onChanged,
  onMergeStarted,
  onOpenView,
  onCompare,
  movedInMerge,
}: {
  targets: SelectionTargets;
  onChanged: (state: ProjectState) => void;
  onMergeStarted: (merge: MergeState) => void;
  movedInMerge: readonly MovedId[];
  onOpenView: (branch: string) => string | null;
  onCompare: (commitId: string) => string | null;
}) {
  const backend = useBackend();
  const contract = useLayoutContract();
  const panel = useRef<HTMLDivElement>(null);
  const [historyOpen, setHistoryOpen] = useState(true);
  const [height, setHeight] = useStoredSize("git-history", HISTORY_HEIGHT);
  // The history keeps at most what the panel leaves above it; without a layout (no height
  // yet) there is no upper bound.
  const historyMax = () => {
    const room = panel.current?.clientHeight ?? 0;
    return room > 0 ? room - ABOVE_HISTORY_MIN_HEIGHT : Infinity;
  };
  const projectName = useProject(nameOf);
  const arrivedInMain = useProject(arrivedInMainOf);
  const workingChanges = useProject(workingChangesOf);
  const remote = useRemote();
  const current = useCurrentBranch();
  // The call to the Remote that runs, and why the last one was refused.
  const [running, setRunning] = useState<Exchange | null>(null);
  const [refusal, setRefusal] = useState<string | null>(null);
  // The own objects the last Pull moved up (#463), until the band is closed.
  const [moved, setMoved] = useState<readonly MovedId[]>([]);
  useEffect(() => {
    if (movedInMerge.length > 0) {
      setMoved(movedInMerge);
    }
  }, [movedInMerge]);

  // The objects that arrived in `main` on opening (#544) stay in the state; the band can be closed.
  const [arrivalClosed, setArrivalClosed] = useState(false);
  const arrived = arrivalClosed ? [] : (arrivedInMain ?? []);

  // A new state of the project has the Working Changes of the folder as it is now, also edited by
  // hand, and makes the other parts load anew, as after a new branch.
  async function refresh() {
    const result = await backend.projectState();
    if (result.status === "ok") {
      onChanged(result.data);
    }
  }

  /** Runs `call` to the Remote as `exchange`, unless one runs; then every part loads anew. */
  async function exchange(
    kind: Exchange,
    call: () => Promise<Result<ModelBranch[], ErrorMessage>>,
  ) {
    if (running !== null) {
      return;
    }
    setRunning(kind);
    setRefusal(null);
    const result = await call();
    setRunning(null);
    if (result.status === "ok") {
      await refresh();
    } else {
      setRefusal(result.error.message);
    }
  }

  const startSignIn = useStartGithubSignIn();

  /**
   * „Mit GitHub anmelden“ (#410, after an expired access too, Story 7): the core starts the
   * sign-in, GitHub's page opens in the browser and its dialog waits for it (#419).
   */
  async function signIn() {
    const failure = await startSignIn();
    // Started, the refusal stays (and the button with it) until the sign-in has gone through.
    if (failure !== null) {
      setRefusal(failure);
    }
  }

  // Signed in (#420): the panel shows itself anew, the call GitHub refused is not repeated.
  useOnGithubAccountChange(() => {
    setRefusal((message) =>
      message === ACCESS_EXPIRED || message === NOT_SIGNED_IN ? null : message,
    );
    void refresh();
  });

  const openModelCommit = useOpenModelCommit();
  // The name of the Upstream the dialog names; before the first opening there is none.
  const askAboutChanges = useDialogFor<string | undefined>({
    id: PULL_CHANGES_DIALOG,
    title: "Du hast Änderungen, die nicht committet sind",
    component: (upstream) =>
      upstream === undefined ? (
        <></>
      ) : (
        <SwitchChangesDialog
          dialog={PULL_CHANGES_DIALOG}
          branch={upstream}
          texts={{
            question: `Pull von „${upstream}“? Die Änderungen im Projekt lassen sich committen oder verwerfen.`,
            warning:
              "Alle Änderungen seit dem letzten Commit gehen verloren, auch neue Dateien. Wirklich verwerfen und pullen?",
            discard: "Verwerfen und pullen",
          }}
          onCommit={() => openModelCommit(() => void pull(null))}
          onDiscard={() => pull({ kind: "discard" })}
        />
      ),
  });

  /**
   * Pull (#406), with `choice` for Working Changes; `null` is the answer „nothing yet“: if
   * Working Changes block it, the dialog asks. Returns the core's message if it did not take
   * place for another reason with a `choice` (the dialog shows it), `null` otherwise.
   */
  async function pull(choice: SwitchChoice | null): Promise<string | null> {
    setRunning("pull");
    setRefusal(null);
    const result = await backend.pullRemote(choice);
    setRunning(null);
    if (result.status === "ok") {
      const pulled = result.data;
      if (pulled.kind === "fastForwarded") {
        onChanged(pulled.project);
      } else {
        if (pulled.kind === "merging") {
          setMoved(pulled.moved);
          onMergeStarted(pulled.merge);
        }
        await refresh();
      }
      return null;
    }
    if (choice !== null) {
      return result.error.message;
    }
    // The core's message is the same for every reason; Working Changes are asked for.
    const changes = await backend.workingChanges();
    if (changes.status === "ok" && changes.data.entries.length > 0) {
      askAboutChanges(current?.upstream?.name ?? "origin");
    } else {
      setRefusal(result.error.message);
    }
    return null;
  }

  // Why nothing changes the project now, while a long action runs (#503).
  const locked = useLockReason();
  // Why Fetch and Push cannot run now: without a Remote, or while a call runs.
  const remoteImpossible =
    running !== null ? EXCHANGES[running] : remote === null ? NO_REMOTE : null;
  // Pull also not without an Upstream of the current branch, nor while a long action runs.
  const pullImpossible =
    remoteImpossible ??
    (current !== null && current !== undefined && current.upstream === undefined
      ? noUpstream(current.name)
      : locked);

  return (
    <div ref={panel} className="git-panel">
      {moved.length === 0 ? null : <MovedBand text={movedText(moved)} onClose={() => setMoved([])} />}
      {arrived.length === 0 ? null : (
        <MovedBand text={arrivedText(arrived)} onClose={() => setArrivalClosed(true)} />
      )}
      <GitRemote
        remote={remote}
        busy={running !== null}
        projectName={projectName}
        onConnect={(address) => void exchange("connect", () => backend.connectRemote(address))}
        onConnectNew={(name, hidden) =>
          void exchange("connect", () => backend.connectNewGithubRepository(name, hidden))
        }
        onSignIn={() => void signIn()}
      />
      <div className="git-changes-part">
        <GitWorkingChanges {...workingChanges} targets={targets} />
      </div>
      {historyOpen ? (
        <Separator
          label="Höhe des Verlaufs"
          size={height}
          onSize={setHeight}
          min={HISTORY_MIN_HEIGHT}
          max={historyMax}
          grow="up"
        />
      ) : null}
      <section className="git-history-part" aria-label="Verlauf">
        <div className="git-section-bar">
          <button
            type="button"
            className="git-section-head"
            aria-expanded={historyOpen}
            onClick={() => setHistoryOpen((shown) => !shown)}
          >
            Verlauf
          </button>
          <GitBranches
            onChanged={onChanged}
            onMergeStarted={(merge, movedUp) => {
              if (movedUp !== undefined) {
                setMoved(movedUp);
              }
              onMergeStarted(merge);
            }}
            onOpenView={onOpenView}
          />
          <SymbolButton
            icon="fetch"
            name="Fetch"
            size={16}
            className={`git-section-action${running === "fetch" ? " git-running" : ""}`}
            impossible={remoteImpossible}
            onClick={() => void exchange("fetch", () => backend.fetchRemote())}
          />
          <SymbolButton
            icon="pull"
            name="Pull"
            size={16}
            className={`git-section-action${running === "pull" ? " git-running" : ""}`}
            impossible={pullImpossible}
            onClick={() => void pull(null)}
          />
          <SymbolButton
            icon="push"
            name="Push"
            size={16}
            className={`git-section-action${running === "push" ? " git-running" : ""}`}
            impossible={remoteImpossible}
            onClick={() => void exchange("push", () => backend.pushRemote())}
          />
          <SymbolButton
            icon="refresh"
            name="Aktualisieren"
            size={16}
            className="git-section-action"
            onClick={() => void refresh()}
          />
          <SymbolButton
            icon="new-branch"
            name="Neuer Branch…"
            size={16}
            className="git-section-action"
            impossible={locked}
            onClick={() => contract.openDialog(NEW_BRANCH_DIALOG)}
          />
        </div>
        {running === null ? null : (
          <p className="git-message git-progress" role="status">
            {EXCHANGES[running]}
          </p>
        )}
        {refusal === null ? null : (
          <p className="git-message git-refusal" role="alert">
            {refusal}
          </p>
        )}
        <SignInAgain refusal={refusal} className="git-sign-in-again" onSignIn={() => void signIn()} />
        <div className="git-section-body" hidden={!historyOpen} style={{ height }}>
          <GitHistory
            hasWorkingChanges={(workingChanges.changes?.entries.length ?? 0) > 0}
            onChanged={onChanged}
            onCompare={onCompare}
            github={remote?.page?.url ?? null}
          />
        </div>
      </section>
    </div>
  );
});

const nameOf = (project: ProjectState) => project.name;
const arrivedInMainOf = (project: ProjectState) => project.arrivedInMain;
const workingChangesOf = (project: ProjectState) => ({
  changes: project.workingChanges ?? null,
  failure: project.workingChangesFailure ?? null,
});

/**
 * The Remote of the open project (#405), loaded anew whenever the repository may have changed;
 * `undefined` while it loads, `null` without one or if it cannot be read.
 */
function useRemote(): ProjectRemote | null | undefined {
  const backend = useBackend();
  const [{ remote }, setRemote] = useKeptState<{ remote: ProjectRemote | null | undefined }>({
    remote: undefined,
  });
  useAnswerEffect(["repository"], (failed) => {
    // Only the answer for the newest state counts.
    let current = true;
    void backend.remote().then((result) => {
      if (current) {
        setRemote({ remote: result.status === "ok" ? result.data : null });
        if (result.status === "error") {
          failed();
        }
      }
    });
    return () => {
      current = false;
    };
  }, [backend, setRemote]);
  return remote;
}

/**
 * The current Model Branch (#406), for the Upstream Pull needs; `undefined` while
 * it loads, `null` if it cannot be read.
 */
function useCurrentBranch(): ModelBranch | null | undefined {
  const { loaded } = useBranches();
  switch (loaded.kind) {
    case "loading":
      return undefined;
    case "failed":
      return null;
    case "loaded":
      return loaded.branches.find((branch) => branch.current) ?? null;
  }
}
