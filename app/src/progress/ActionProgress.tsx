import { useRunningAction } from "../backend/BackendContext";
import { ACTION_TEXTS, type RunningAction } from "../backend/BackendGuard";
import "./ActionProgress.css";

/**
 * The bar of the long action that runs, e.g. the opening of a project (#502): what it does and
 * how far it has come, „120 / 501 Bauteile“; without a number before the first report and while
 * nothing is counted (0 of 0). Full, it begins to pulse if the action goes on for a while, e.g.
 * with the Push of „In main mergen“.
 * Nothing while none runs or for a short one (see `SHOWN_AFTER_MS`). With `floating` it lies over the
 * content instead of taking a place in it, so nothing moves when it comes and goes: the shell
 * shows it so, and while a dialog is open, the dialog (`ModalDialog`), which lies over all else.
 */
export function ActionProgress({ floating = false }: { floating?: boolean }) {
  const running = useRunningAction();
  if (running === null) {
    return null;
  }
  const { label } = ACTION_TEXTS[running.action];
  // „0 of 0“ says that the action has begun to replace the project, not how far it is (#667).
  const progress = running.progress?.total === 0 ? null : running.progress;
  const count = progress === null ? null : `${progress.done} / ${progress.total} Bauteile`;
  return (
    <div className={floating ? "action-progress floating" : "action-progress"}>
      <div className="action-progress-text">
        <span>{`${label} …`}</span>
        {count === null ? null : <span className="action-progress-count">{count}</span>}
      </div>
      <div
        className="action-progress-track"
        role="progressbar"
        aria-label={label}
        aria-valuemin={0}
        aria-valuemax={progress?.total}
        aria-valuenow={progress?.done}
        aria-valuetext={count ?? undefined}
      >
        <div
          className={["action-progress-fill", fillKind(progress)].join(" ").trim()}
          style={
            progress === null
              ? undefined
              : { width: `${(100 * progress.done) / progress.total}%` }
          }
        />
      </div>
    </div>
  );
}

/** The class of the bar for `progress`: how it moves while nobody knows how much is left. */
function fillKind(progress: RunningAction["progress"]): string {
  if (progress === null) {
    return "unknown";
  }
  return progress.done === progress.total ? "complete" : "";
}
