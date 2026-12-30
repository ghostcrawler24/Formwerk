import { useCallback, useId, useRef, useState, type KeyboardEvent } from "react";

import type { ProjectOverrideRule } from "../backend/BackendClient";
import { useDismiss } from "../layout/useDismiss";
import "./OverrideRulesChoice.css";

/**
 * The choice „Override-Regeln“ at the plan (#590): a button with the number of the rules that
 * are on, which opens a small popup with the `rules` of the project. First those of `active`, the
 * ones that draw, in their order, each with „nach oben“ and „nach unten“; where two say something
 * different of the same component, the lower one wins. Then the others in the order of the
 * project; one switched on comes last, so it wins. Every change hands the new list to `onChange`,
 * whose promise ends once the plans are drawn with it; until then the popup shows that list, so
 * that a second click does not lose the first. The rules change only how the floor plans are
 * drawn and hold for the session, not in the project. Escape and a click elsewhere close the
 * popup.
 */
export function OverrideRulesChoice({
  rules,
  active,
  onChange,
}: {
  rules: readonly ProjectOverrideRule[];
  active: readonly string[];
  onChange: (ruleIds: readonly string[]) => Promise<void>;
}) {
  const [open, setOpen] = useState(false);
  // The list handed to `onChange` last, until it is drawn.
  const [wanted, setWanted] = useState<readonly string[] | null>(null);
  const changes = useRef(0);
  const element = useRef<HTMLDivElement>(null);
  const button = useRef<HTMLButtonElement>(null);
  const popupId = useId();
  const close = useCallback(() => setOpen(false), []);
  useDismiss(open, element, close, { escape: false });

  const on = wanted ?? active;
  const drawing = on.flatMap((id) => rules.find((rule) => rule.id === id) ?? []);
  const others = rules.filter(({ id }) => !on.includes(id));

  const change = (ruleIds: readonly string[]) => {
    const number = ++changes.current;
    setWanted(ruleIds);
    void onChange(ruleIds).finally(() => {
      if (number === changes.current) {
        setWanted(null);
      }
    });
  };
  /** Moves the rule at `index` of those that draw by `step` places. */
  const move = (index: number, step: 1 | -1) => {
    const ids = drawing.map(({ id }) => id);
    const [moved] = ids.splice(index, 1);
    ids.splice(index + step, 0, moved);
    change(ids);
  };
  const onKeyDown = (event: KeyboardEvent) => {
    if (open && event.key === "Escape") {
      event.stopPropagation();
      close();
      button.current?.focus();
    }
  };

  return (
    <div className="override-rules" ref={element} onKeyDown={onKeyDown}>
      <button
        ref={button}
        type="button"
        className="btn"
        title="Override-Regeln, die den Grundriss nach Kriterien anders zeichnen"
        aria-haspopup="dialog"
        aria-expanded={open}
        aria-controls={open ? popupId : undefined}
        onClick={() => setOpen(!open)}
      >
        {drawing.length === 0 ? "Override-Regeln" : `Override-Regeln (${drawing.length})`}
      </button>
      {open ? (
        <div
          id={popupId}
          className="override-rules-popup popup"
          role="dialog"
          aria-label="Override-Regeln"
        >
          {rules.length === 0 ? (
            <p className="override-rules-note">
              Das Projekt hat keine Override-Regeln. Neue legst du im Menü Attribute an.
            </p>
          ) : (
            <>
              <ul className="override-rules-list">
                {drawing.map(({ id, name }, index) => (
                  <li key={id} className="override-rules-entry">
                    <label className="override-rules-name">
                      <input
                        type="checkbox"
                        checked
                        onChange={() => change(on.filter((other) => other !== id))}
                      />
                      {name}
                    </label>
                    <button
                      type="button"
                      className="btn"
                      aria-label={`${name} nach oben`}
                      disabled={index === 0}
                      onClick={() => move(index, -1)}
                    >
                      ↑
                    </button>
                    <button
                      type="button"
                      className="btn"
                      aria-label={`${name} nach unten`}
                      disabled={index === drawing.length - 1}
                      onClick={() => move(index, 1)}
                    >
                      ↓
                    </button>
                  </li>
                ))}
                {others.map(({ id, name }) => (
                  <li key={id} className="override-rules-entry">
                    <label className="override-rules-name">
                      <input
                        type="checkbox"
                        checked={false}
                        onChange={() => change([...drawing.map((rule) => rule.id), id])}
                      />
                      {name}
                    </label>
                  </li>
                ))}
              </ul>
              <p className="override-rules-note">Bei Widerspruch gewinnt die untere Regel.</p>
            </>
          )}
        </div>
      ) : null}
    </div>
  );
}
