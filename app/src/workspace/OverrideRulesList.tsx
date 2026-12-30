import { useRef, useState } from "react";

import type { ProjectOverrideRule } from "../backend/BackendClient";
import { useLockReason } from "../backend/BackendContext";
import { LockableButton } from "./LockableButton";
import "./OverrideRulesList.css";

interface OverrideRulesProps {
  /** The Override-Regeln of the project. */
  rules: readonly ProjectOverrideRule[];
  /** The IDs of those that draw the view, in their order; one the project lacks is passed over. */
  active: readonly string[];
  /** Takes the IDs of those that draw from now on; its promise ends once they do. */
  onChange: (ruleIds: readonly string[]) => Promise<void>;
}

/** Those of `rules` that `ids` name, in the order of `ids`. */
function named(
  rules: readonly ProjectOverrideRule[],
  ids: readonly string[],
): readonly ProjectOverrideRule[] {
  return ids.flatMap((id) => rules.find((rule) => rule.id === id) ?? []);
}

/**
 * The own Override-Regeln of a Saved View (#594) by their `names`, in the order they draw, and
 * „Regeln des Projekts“, which goes back to those of the project, none of them on, with `onLeave`.
 */
export function OwnOverrideRules({
  names,
  onLeave,
}: {
  names: readonly string[];
  onLeave: () => void;
}) {
  return (
    <>
      {names.length === 0 ? (
        <p className="override-rules-note">Keine eigene Regel: Nichts wird anders gezeichnet.</p>
      ) : (
        <ol className="override-rules-list" aria-label="Eigene Override-Regeln">
          {names.map((name, index) => (
            <li key={index} className="override-rules-entry">
              <span className="override-rules-name">{name}</span>
            </li>
          ))}
        </ol>
      )}
      <LockableButton
        type="button"
        className="btn"
        title="Statt der eigenen Regeln wieder aus denen des Projekts wählen"
        onClick={onLeave}
      >
        Regeln des Projekts
      </LockableButton>
    </>
  );
}

/**
 * The Override-Regeln of a view to switch on and to order: first those of `active`, the ones that
 * draw, in their order, each with „nach oben“ and „nach unten“; where two say something different
 * of the same component, the lower one wins. Then the others in the order of the project; one
 * switched on comes last, so it wins. Every change hands the new list to `onChange`; until its
 * promise ends the list shown is that one, so that a second click does not lose the first. Locked
 * while a long action runs.
 */
export function OverrideRulesList({ rules, active, onChange }: OverrideRulesProps) {
  const locked = useLockReason();
  // The list handed to `onChange` last, until it is drawn.
  const [wanted, setWanted] = useState<readonly string[] | null>(null);
  const changes = useRef(0);
  const drawing = named(rules, wanted ?? active);
  const others = rules.filter((rule) => !drawing.includes(rule));

  const change = (next: readonly ProjectOverrideRule[]) => {
    const number = ++changes.current;
    const ids = next.map(({ id }) => id);
    setWanted(ids);
    void onChange(ids).finally(() => {
      if (number === changes.current) {
        setWanted(null);
      }
    });
  };
  /** Moves the rule at `index` of those that draw by `step` places. */
  const move = (index: number, step: 1 | -1) => {
    const next = [...drawing];
    const [moved] = next.splice(index, 1);
    next.splice(index + step, 0, moved);
    change(next);
  };

  if (rules.length === 0) {
    return (
      <p className="override-rules-note">
        Das Projekt hat keine Override-Regeln. Neue legst du im Menü Attribute an.
      </p>
    );
  }
  return (
    <>
      <ul className="override-rules-list" title={locked ?? undefined}>
        {drawing.map((rule, index) => (
          <li key={rule.id} className="override-rules-entry">
            <label className="override-rules-name">
              <input
                type="checkbox"
                checked
                disabled={locked !== null}
                onChange={() => change(drawing.filter((other) => other !== rule))}
              />
              {rule.name}
            </label>
            <button
              type="button"
              className="btn"
              aria-label={`${rule.name} nach oben`}
              disabled={locked !== null || index === 0}
              onClick={() => move(index, -1)}
            >
              ↑
            </button>
            <button
              type="button"
              className="btn"
              aria-label={`${rule.name} nach unten`}
              disabled={locked !== null || index === drawing.length - 1}
              onClick={() => move(index, 1)}
            >
              ↓
            </button>
          </li>
        ))}
        {others.map((rule) => (
          <li key={rule.id} className="override-rules-entry">
            <label className="override-rules-name">
              <input
                type="checkbox"
                checked={false}
                disabled={locked !== null}
                onChange={() => change([...drawing, rule])}
              />
              {rule.name}
            </label>
          </li>
        ))}
      </ul>
      <p className="override-rules-note">Bei Widerspruch gewinnt die untere Regel.</p>
    </>
  );
}
