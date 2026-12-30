import {
  useCallback,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
  type CSSProperties,
  type KeyboardEvent,
} from "react";

import type { Registration } from "./contract";
import { UnsavedMark } from "./UnsavedMark";
import "./TabStrip.css";

/** How far one line of the mouse wheel scrolls where it counts in lines, in px. */
const WHEEL_LINE = 16;

/** The part of the visible strip an arrow goes on by, so that a tab seen before stays in sight. */
const ARROW_STEP = 0.7;

/**
 * The tabs of the middle in one row, each with its ×. With more than fit it has no scroll bar
 * (#598): the arrows at its ends show that there are more and go there, the mouse wheel scrolls it,
 * and the arrow keys, Pos1 and Ende move the focus from tab to tab, which comes into sight.
 * `active` is always wholly in sight: a new one scrolls there, and it stays at the edge while the
 * others scroll past below it. A long title is cut, the tooltip has all of it.
 */
export function TabStrip({
  tabs,
  active,
  tabId,
  panelId,
  onSelect,
  onClose,
}: {
  tabs: readonly Registration[];
  active: Registration;
  /** The id of the button of a tab, and that of the panel the active one shows. */
  tabId: (tab: Registration) => string;
  panelId: string;
  onSelect: (id: string) => void;
  onClose: (id: string) => void;
}) {
  const strip = useRef<HTMLDivElement>(null);
  const [more, setMore] = useState({ before: false, after: false });

  const measure = useCallback(() => {
    const { scrollLeft, scrollWidth, clientWidth } = strip.current!;
    const before = scrollLeft > 0;
    // Widths are rounded, so the end may be missed by less than 1 px.
    const after = scrollLeft + clientWidth < scrollWidth - 1;
    setMore((known) =>
      known.before === before && known.after === after ? known : { before, after },
    );
  }, []);

  // What moves the active tab: another one, other tabs beside it, other titles.
  const activeIndex = tabs.indexOf(active);
  const titles = tabs.map(({ title }) => title).join("\n");
  useLayoutEffect(() => {
    reveal(strip.current!, activeIndex, activeIndex);
    measure();
  }, [activeIndex, titles, measure]);

  // The width of the middle changes, or an arrow comes or goes.
  useEffect(() => {
    if (typeof ResizeObserver === "undefined") {
      return;
    }
    const observer = new ResizeObserver(() => {
      reveal(strip.current!, activeIndex, activeIndex);
      measure();
    });
    observer.observe(strip.current!);
    return () => observer.disconnect();
  }, [activeIndex, measure]);

  // React listens to the wheel passively, where it cannot be kept from the page.
  useEffect(() => {
    const element = strip.current!;
    const onWheel = (event: WheelEvent) => {
      if (element.scrollWidth <= element.clientWidth || event.ctrlKey) {
        return;
      }
      event.preventDefault();
      const delta = Math.abs(event.deltaX) > Math.abs(event.deltaY) ? event.deltaX : event.deltaY;
      element.scrollLeft += event.deltaMode === WheelEvent.DOM_DELTA_LINE ? delta * WHEEL_LINE : delta;
    };
    element.addEventListener("wheel", onWheel, { passive: false });
    return () => element.removeEventListener("wheel", onWheel);
  }, []);

  const onKeyDown = (event: KeyboardEvent<HTMLButtonElement>, index: number) => {
    const next = { ArrowLeft: index - 1, ArrowRight: index + 1, Home: 0, End: tabs.length - 1 }[
      event.key
    ];
    if (next === undefined || event.ctrlKey || event.altKey || event.shiftKey || event.metaKey) {
      return;
    }
    // Pos1 would show the whole plan.
    event.preventDefault();
    event.stopPropagation();
    strip.current!.children[next]?.querySelector<HTMLElement>(".shell-tab")?.focus();
  };

  const go = (direction: 1 | -1) => {
    strip.current!.scrollLeft += direction * strip.current!.clientWidth * ARROW_STEP;
  };

  return (
    <div className="shell-tab-strip">
      {more.before || more.after ? (
        <button
          type="button"
          className="shell-tab-arrow"
          aria-label="Tabs davor zeigen"
          title="Tabs davor zeigen"
          tabIndex={-1}
          disabled={!more.before}
          onClick={() => go(-1)}
        >
          ‹
        </button>
      ) : null}
      <div
        ref={strip}
        className={more.before || more.after ? "shell-tabs shell-tabs--more" : "shell-tabs"}
        role="tablist"
        onScroll={measure}
      >
        {tabs.map((tab, index) => (
          <div
            key={tab.id}
            className={tab === active ? "shell-tab-item shell-tab-item--active" : "shell-tab-item"}
            role="presentation"
            onFocus={() => reveal(strip.current!, index, activeIndex)}
          >
            <button
              type="button"
              id={tabId(tab)}
              className="shell-tab"
              role="tab"
              title={tab.title}
              aria-selected={tab === active}
              aria-controls={tab === active ? panelId : undefined}
              onClick={() => onSelect(tab.id)}
              onKeyDown={(event) => onKeyDown(event, index)}
            >
              {tab.accent === undefined ? null : (
                <span
                  className="shell-tab-accent"
                  aria-hidden="true"
                  style={{ "--tab-accent": tab.accent } as CSSProperties}
                />
              )}
              {tab.title}
              {tab.unsaved === true ? (
                <>
                  {" "}
                  <UnsavedMark />
                </>
              ) : null}
            </button>
            <button
              type="button"
              className="shell-tab-close"
              aria-label={`${tab.title} schließen`}
              title={
                tab.unsaved === true
                  ? `${tab.title} schließen: Ungespeichertes wird verworfen`
                  : `${tab.title} schließen`
              }
              onClick={() => onClose(tab.id)}
            >
              ×
            </button>
          </div>
        ))}
      </div>
      {more.before || more.after ? (
        <button
          type="button"
          className="shell-tab-arrow"
          aria-label="Weitere Tabs zeigen"
          title="Weitere Tabs zeigen"
          tabIndex={-1}
          disabled={!more.after}
          onClick={() => go(1)}
        >
          ›
        </button>
      ) : null}
    </div>
  );
}

/**
 * Scrolls `strip` as little as needed to have its tab `index` wholly in sight, beside the one
 * `activeIndex`, which may stand at the edge over the others.
 */
function reveal(strip: HTMLElement, index: number, activeIndex: number): void {
  const items = Array.from(strip.children) as HTMLElement[];
  // The place in the row: the active tab, held at the edge, gives another as its `offsetLeft`.
  const left = items.slice(0, index).reduce((sum, { offsetWidth }) => sum + offsetWidth, 0);
  const right = left + items[index].offsetWidth;
  const activeWidth = items[activeIndex].offsetWidth;
  const first = left - (index > activeIndex ? activeWidth : 0);
  const last = right + (index < activeIndex ? activeWidth : 0) - strip.clientWidth;
  if (strip.scrollLeft > first) {
    strip.scrollLeft = first;
  } else if (strip.scrollLeft < last) {
    strip.scrollLeft = last;
  }
}
