import { useRunningAction } from "../backend/BackendContext";
import { ACTION_TEXTS } from "../backend/BackendGuard";
import "./ActionProgress.css";

/**
 * The bar of the long action that runs, e.g. the opening of a project (#502): what it does and
 * how far it has come, „120 / 501 Bauteile“; before the first report without a number. Nothing
 * while none runs or for a short one (see `SHOWN_AFTER_MS`). With `floating` it lies over the
 * content instead of taking a place in it, so nothing moves when it comes and goes.
 */
export function ActionProgress({ floating = false }: { floating?: boolean }) {
  const running = useRunningAction();
  if (running === null) {
    return null;
  }
  const { label } = ACTION_TEXTS[running.action];
  const { progress } = running;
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
          className={progress === null ? "action-progress-fill unknown" : "action-progress-fill"}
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
