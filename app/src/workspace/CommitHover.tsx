import {
  useCallback,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
  type CSSProperties,
  type ReactNode,
} from "react";

import type { HistoryCommit, ProjectIdAlias } from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import { SymbolButton } from "../layout/SymbolButton";
import { CommitText } from "./CommitText";
import "./CommitHover.css";

/** How long the pointer rests on a commit before its hover opens, in ms. */
export const HOVER_DELAY = 500;

/** How long the hover stays after the pointer left row and hover, in ms. */
const CLOSE_DELAY = 200;

/** The room the hover keeps from the edges of the window and from its row, in px. */
const MARGIN = 8;
const GAP = 4;

/** How many characters of a commit ID the history shows, as Git does. */
const SHORT_ID_LENGTH = 7;

/** The Kurz-ID of a commit: the first {@link SHORT_ID_LENGTH} characters of its ID. */
export function shortId(id: string): string {
  return id.slice(0, SHORT_ID_LENGTH);
}

/** The commit a hover shows and the row it stands beside. */
export interface Hovered {
  readonly commit: HistoryCommit;
  readonly row: HTMLElement;
}

/**
 * The state of the hover of the history (#425): at most one, for the commit `shown`. `point`
 * starts the time after which the hover of a commit opens (the pointer came onto its row),
 * `focus` opens it at once (the keyboard focus came onto its title). `leave` closes it after a
 * short time, which `stay` stops (the pointer came onto the hover), `close` closes it at once.
 */
export function useCommitHover() {
  const [shown, setShown] = useState<Hovered | null>(null);
  // The ID of the commit shown, for the handlers that run between two renders.
  const shownId = useRef<string | null>(null);
  const opening = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  const closing = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  const stop = useCallback(() => {
    clearTimeout(opening.current);
    clearTimeout(closing.current);
  }, []);
  useEffect(() => stop, [stop]);
  const show = useCallback((next: Hovered | null) => {
    shownId.current = next?.commit.id ?? null;
    setShown(next);
  }, []);

  const point = useCallback(
    (commit: HistoryCommit, row: HTMLElement) => {
      stop();
      if (shownId.current !== commit.id) {
        opening.current = setTimeout(() => show({ commit, row }), HOVER_DELAY);
      }
    },
    [stop, show],
  );
  const focus = useCallback(
    (commit: HistoryCommit, row: HTMLElement) => {
      stop();
      show({ commit, row });
    },
    [stop, show],
  );
  const leave = useCallback(() => {
    stop();
    closing.current = setTimeout(() => show(null), CLOSE_DELAY);
  }, [stop, show]);
  const close = useCallback(() => {
    stop();
    show(null);
  }, [stop, show]);
  return { shown, point, focus, leave, stay: stop, close };
}

/**
 * The hover of a commit in the history (#425), as in the graph of VS Code: author and time
 * (relative, and with date), the title, the whole description with its line breaks, the
 * Validation Warnings, the names of the branches at it (`tags`), and the Kurz-ID with „ID
 * kopieren“; „Auf GitHub öffnen“ opens the commit on the page of the repository, `github`,
 * only if there is one. It stands beside `row`, within the window, and wraps long text rather
 * than scrolling sideways. Escape and scrolling beside it close it (`onClose`); the pointer
 * coming onto it and leaving it again is `onEnter` and `onLeave`.
 */
export function CommitHover({
  id,
  hovered,
  tags,
  github,
  aliases,
  onEnter,
  onLeave,
  onClose,
}: {
  id: string;
  hovered: Hovered;
  tags: ReactNode;
  github: string | null;
  /** The IDs shown under another one (#461): `#` references in the text show the current ID. */
  aliases?: readonly ProjectIdAlias[];
  onEnter: () => void;
  onLeave: () => void;
  onClose: () => void;
}) {
  const backend = useBackend();
  const box = useRef<HTMLDivElement>(null);
  const [place, setPlace] = useState<CSSProperties>({ visibility: "hidden" });
  const [copied, setCopied] = useState(false);
  const { commit, row } = hovered;
  const short = shortId(commit.id);

  // Beside the row, at its right if there is room, else at its left; never beyond the window.
  useLayoutEffect(() => {
    const element = box.current;
    if (element === null) {
      return;
    }
    const anchor = row.getBoundingClientRect();
    const { width, height } = element.getBoundingClientRect();
    const right = anchor.right + GAP;
    const left =
      right + width <= window.innerWidth - MARGIN
        ? right
        : Math.max(MARGIN, Math.min(anchor.left - GAP - width, window.innerWidth - MARGIN - width));
    const top = Math.max(MARGIN, Math.min(anchor.top, window.innerHeight - MARGIN - height));
    setPlace({ left: `${left}px`, top: `${top}px` });
  }, [row, commit]);

  useEffect(() => {
    setCopied(false);
  }, [commit]);

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        onClose();
      }
    };
    // Scrolling the history or anything else moves the row away; scrolling the hover does not.
    const onScroll = (event: Event) => {
      if (!(event.target instanceof Node && box.current?.contains(event.target))) {
        onClose();
      }
    };
    document.addEventListener("keydown", onKey);
    document.addEventListener("scroll", onScroll, true);
    return () => {
      document.removeEventListener("keydown", onKey);
      document.removeEventListener("scroll", onScroll, true);
    };
  }, [onClose]);

  async function copy() {
    try {
      await navigator.clipboard.writeText(short);
      setCopied(true);
    } catch {
      setCopied(false);
    }
  }

  return (
    <div
      ref={box}
      id={id}
      className="commit-hover popup"
      role="dialog"
      aria-label={`Commit ${short}`}
      style={place}
      onMouseEnter={onEnter}
      onMouseLeave={onLeave}
    >
      <p className="commit-hover-by">
        <span className="commit-hover-author">{commit.author}</span>
        {", "}
        <span>{`${relativeTime(commit.time)} (${dateAndTime(commit.time)})`}</span>
      </p>
      <p className="commit-hover-title">
        <CommitText text={commit.title} aliases={aliases} />
      </p>
      {commit.description === "" ? null : (
        <p className="commit-hover-description">
          <CommitText text={commit.description} aliases={aliases} />
        </p>
      )}
      {commit.warnings.length === 0 ? null : (
        <ul className="commit-hover-warnings" aria-label="Warnungen">
          {commit.warnings.map((warning) => (
            <li key={warning}>{warning}</li>
          ))}
        </ul>
      )}
      {tags === null ? null : <div className="commit-hover-tags">{tags}</div>}
      <div className="commit-hover-foot">
        <code className="commit-hover-id">{short}</code>
        <SymbolButton
          icon="copy"
          name="ID kopieren"
          size={16}
          className="commit-hover-action"
          onClick={() => void copy()}
        />
        {copied ? (
          <span className="commit-hover-copied" role="status">
            Kopiert
          </span>
        ) : null}
        {github === null ? null : (
          <SymbolButton
            icon="open-external"
            name="Auf GitHub öffnen"
            size={16}
            className="commit-hover-action"
            onClick={() => void backend.openGithubPage(`${github}/commit/${commit.id}`)}
          />
        )}
      </div>
    </div>
  );
}

/** The steps of {@link relativeTime}: a unit and how many seconds it has. */
const UNITS: readonly [Intl.RelativeTimeFormatUnit, number][] = [
  ["year", 365 * 24 * 3600],
  ["month", 30 * 24 * 3600],
  ["week", 7 * 24 * 3600],
  ["day", 24 * 3600],
  ["hour", 3600],
  ["minute", 60],
];

/** How long ago `seconds` (since 1970) is, in German: „vor 5 Minuten“, „gerade eben“. */
function relativeTime(seconds: number): string {
  const ago = Date.now() / 1000 - seconds;
  const words = new Intl.RelativeTimeFormat("de-DE", { numeric: "always" });
  for (const [unit, length] of UNITS) {
    if (ago >= length) {
      return words.format(-Math.floor(ago / length), unit);
    }
  }
  return "gerade eben";
}

/** The date and time of `seconds` (since 1970) in full: „21.11.2026, 19:27“. */
function dateAndTime(seconds: number): string {
  return new Date(seconds * 1000).toLocaleString("de-DE", {
    day: "2-digit",
    month: "2-digit",
    year: "numeric",
    hour: "2-digit",
    minute: "2-digit",
  });
}
