import { useCallback, useEffect, useId, useRef, useState, type FocusEvent, type KeyboardEvent } from "react";

import type {
  DisplayStyle,
  OwnSettings,
  ProjectModelViewOptions,
  ProjectOverrideRule,
  ProjectPenSet,
  ProjectRenovationFilter,
} from "../backend/BackendClient";
import { useDismiss } from "../layout/useDismiss";
import { OverrideRulesList, OwnOverrideRules } from "./OverrideRulesList";
import { DISPLAY_STYLES, OWN_KINDS, ownRuleNames, type OwnKind } from "./SavedViews";
import { OWN_SETTINGS, ViewChoice } from "./ViewChoice";
import "./ViewDisplay.css";

/** How a floor plan is drawn: what the project offers, what applies, and who takes another. */
export interface ViewDisplayProps {
  /** The Pen Sets of the project and the one the plan is drawn with (#185). */
  penSets: readonly ProjectPenSet[];
  penSet: string;
  onPenSetChange: (penSetId: string) => void;
  /** The Umbau-Filters of the project and the one that hides components (#326). */
  renovationFilters: readonly ProjectRenovationFilter[];
  renovationFilter: string;
  onRenovationFilterChange: (filterId: string) => void;
  /** The Modellansichtsoptionen of the project and those of the view (#588). */
  modelViewOptions: readonly ProjectModelViewOptions[];
  modelViewOptionsId: string;
  onModelViewOptionsChange: (optionsId: string) => void;
  /** The style the plan is drawn in (#593). */
  displayStyle: DisplayStyle;
  onDisplayStyleChange: (style: DisplayStyle) => void;
  /** The Override-Regeln of the project and the IDs of those that draw, in their order (#590). */
  overrideRules: readonly ProjectOverrideRule[];
  activeOverrideRules: readonly string[];
  onOverrideRulesChange: (ruleIds: readonly string[]) => Promise<void>;
  /** The own values of its Saved View instead of an entry or the rules (#594). */
  own: readonly OwnSettings[];
}

/**
 * The button „Darstellung“ at the floor plan (#598): it folds out, below it, what the view is drawn
 * with: „Stiftset“, „Umbau-Filter“, „Modellansichtsoptionen“, „Stil“ and the
 * Override-Regeln, those of a Saved View or, for the session, of the floor plan of a Storey (#593).
 * A change draws the plan at once. The number behind its name counts what is not the standard, the
 * tooltip names all of it, so that a filter that hides components does not go unnoticed. Open, it
 * has the focus; Escape, a click elsewhere and Tab out of it close it.
 */
export function ViewDisplay(props: ViewDisplayProps) {
  const { overrideRules, activeOverrideRules, own } = props;
  const [open, setOpen] = useState(false);
  const element = useRef<HTMLDivElement>(null);
  const button = useRef<HTMLButtonElement>(null);
  const popup = useRef<HTMLDivElement>(null);
  const popupId = useId();
  const close = useCallback(() => setOpen(false), []);
  useDismiss(open, element, close, { escape: false });

  // The focus goes to the first choice, or while all are greyed out to what holds them.
  useEffect(() => {
    if (open) {
      const first = popup.current?.querySelector<HTMLElement>(
        "select:enabled, input:enabled, button:enabled",
      );
      (first ?? popup.current)?.focus();
    }
  }, [open]);

  const onBlur = (event: FocusEvent) => {
    // Without a target the focus did not go on, e.g. the window lost it.
    if (event.relatedTarget !== null && !element.current?.contains(event.relatedTarget)) {
      close();
    }
  };

  const onKeyDown = (event: KeyboardEvent) => {
    if (open && event.key === "Escape") {
      event.stopPropagation();
      close();
      button.current?.focus();
    }
  };

  const choices = [
    {
      ...choiceOf("penSet", own),
      title: "Stiftset, mit dem der Grundriss gezeichnet wird",
      entries: props.penSets,
      chosen: props.penSet,
      onChoose: props.onPenSetChange,
    },
    {
      ...choiceOf("renovationFilter", own),
      title: "Umbau-Filter, nach dem Bauteile im Grundriss gezeigt werden",
      entries: props.renovationFilters,
      chosen: props.renovationFilter,
      onChoose: props.onRenovationFilterChange,
    },
    {
      ...choiceOf("modelViewOptions", own),
      title: "Modellansichtsoptionen, mit denen der Grundriss gezeichnet wird",
      entries: props.modelViewOptions,
      chosen: props.modelViewOptionsId,
      onChoose: props.onModelViewOptionsChange,
    },
    {
      label: "Stil",
      own: false,
      title: "Stil: mit Flächen und Schraffuren oder nur mit Linien",
      entries: DISPLAY_STYLES.map(({ value, label }) => ({ id: value, name: label })),
      chosen: props.displayStyle,
      onChoose: (id: string) => props.onDisplayStyleChange(id as DisplayStyle),
    },
  ];
  const ownRules = ownRuleNames({ own: [...own] });
  const rules =
    ownRules ??
    activeOverrideRules.flatMap((id) => overrideRules.find((rule) => rule.id === id)?.name ?? []);
  const changed =
    choices.filter(({ own, chosen, entries }) => own || isOther(chosen, entries)).length +
    (rules.length > 0 || ownRules !== null ? 1 : 0);
  const summary = [
    ...choices.map(
      (choice) =>
        `${choice.label}: ${choice.own ? OWN_SETTINGS : (choice.entries.find(({ id }) => id === choice.chosen)?.name ?? "–")}`,
    ),
    `Override-Regeln: ${rules.length === 0 ? "keine" : rules.join(", ")}`,
  ];

  return (
    <div className="view-display" ref={element} onBlur={onBlur} onKeyDown={onKeyDown}>
      <button
        ref={button}
        type="button"
        className="btn view-display-button"
        title={["Womit der Grundriss gezeichnet wird", ...summary].join("\n")}
        aria-haspopup="dialog"
        aria-expanded={open}
        aria-controls={open ? popupId : undefined}
        onClick={() => setOpen(!open)}
      >
        {changed === 0 ? "Darstellung" : `Darstellung (${changed})`}
        <span className="view-display-chevron" aria-hidden="true">
          ▾
        </span>
      </button>
      {open ? (
        <div
          ref={popup}
          id={popupId}
          tabIndex={-1}
          className="view-display-popup popup"
          role="dialog"
          aria-label="Darstellung"
        >
          {choices.map((choice) => (
            <label key={choice.label} className="view-display-field">
              <span className="view-display-label">{choice.label}</span>
              <ViewChoice {...choice} />
            </label>
          ))}
          <div className="view-display-rules" role="group" aria-label="Override-Regeln">
            <span className="view-display-label">
              {ownRules === null ? "Override-Regeln" : "Eigene Override-Regeln"}
            </span>
            {ownRules === null ? (
              <OverrideRulesList
                rules={overrideRules}
                active={activeOverrideRules}
                onChange={props.onOverrideRulesChange}
              />
            ) : (
              <OwnOverrideRules
                names={ownRules}
                onLeave={() => void props.onOverrideRulesChange([])}
              />
            )}
          </div>
        </div>
      ) : null}
    </div>
  );
}

/** The name of the choice of `kind`, and whether the Saved View has `own` values of it (#594). */
function choiceOf(kind: OwnKind, own: readonly OwnSettings[]): { label: string; own: boolean } {
  return { label: OWN_KINDS[kind], own: own.some((settings) => settings.kind === kind) };
}

/** Whether `chosen` is another than the standard, the first of `entries`. */
function isOther(chosen: string, entries: readonly { readonly id: string }[]): boolean {
  return entries.length > 0 && chosen !== entries[0].id;
}
