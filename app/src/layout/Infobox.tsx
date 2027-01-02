import { useId, useRef, useState, type ComponentType, type ReactNode } from "react";

import { PreviewSelect } from "../preview";
import {
  useInfoboxFields,
  type ActionIcon,
  type InfoboxChoiceField,
  type InfoboxCycleField,
  type InfoboxField,
  type InfoboxLengthField,
  type InfoboxLinksField,
  type InfoboxTextField,
  type InfoboxOverride,
} from "./contract";
import { CommitInput } from "./CommitInput";
import { SymbolButton } from "./SymbolButton";
import type { InfoboxFieldKind, InfoboxFieldOf } from "./infoboxKinds";
import "./Infobox.css";

/**
 * The infobox: the fields offered with `useInfobox`, side by side, like the info box of
 * ArchiCAD, on a surface of its own (see `Shell`). Without fields it is empty and takes no
 * space (#430, see `Infobox.css`). Keys typed into a field stay there: no shortcut of a view acts
 * in it (see `leavesKeysAlone`). With a field that asks for it (`wraps`, #648) the fields break
 * into rows instead of scrolling sideways.
 */
export function Infobox() {
  const fields = useInfoboxFields();
  const wraps = fields.some((field) => field.kind === "links" && field.wraps === true);
  return (
    <div
      className={wraps ? "infobox infobox-rows shell-surface" : "infobox shell-surface"}
      role="group"
      aria-label="Infobox"
    >
      {fields.map((field) => {
        const View = FIELD_VIEWS[field.kind] as ComponentType<{ field: InfoboxField }>;
        const override = "override" in field ? field.override : undefined;
        if ("inherited" in field && field.inherited === true && override === undefined) {
          return (
            <div key={field.id} className="infobox-inherited">
              <View field={field} />
            </div>
          );
        }
        return override === undefined ? (
          <View key={field.id} field={field} />
        ) : (
          <OverriddenField key={field.id} label={field.label} override={override}>
            <View field={field} />
          </OverriddenField>
        );
      })}
    </div>
  );
}

/**
 * A field whose value overrides the type of a window or door (#345), marked: a group named
 * „`label`: überschrieben“ with „In Typ übernehmen“ and „Auf Typ zurücksetzen“ beside it, which
 * send nothing more until the one clicked settles.
 */
function OverriddenField({
  label,
  override,
  children,
}: {
  label: string;
  override: InfoboxOverride;
  children: ReactNode;
}) {
  const sending = useRef(false);
  async function send(action: () => void | Promise<void>) {
    if (sending.current) {
      return;
    }
    sending.current = true;
    try {
      await action();
    } finally {
      sending.current = false;
    }
  }
  return (
    <div className="infobox-overridden" role="group" aria-label={`${label}: überschrieben`}>
      {children}
      <SymbolButton
        icon="take-into-type"
        name="In Typ übernehmen"
        size={16}
        className="btn infobox-symbol"
        onClick={() => void send(override.onTakeIntoType)}
      />
      <SymbolButton
        icon="reset-to-type"
        name="Auf Typ zurücksetzen"
        size={16}
        className="btn infobox-symbol"
        onClick={() => void send(override.onResetToType)}
      />
    </div>
  );
}

/**
 * A length as its `format` shows it. What is typed stays until Enter or leaving the field:
 * a number greater than 0 (any number with `signed`, what `allows` says if given), rounded to
 * millimetres, goes to `onCommit` if it differs from the value; anything else marks the field and
 * goes nowhere.
 * After the commit, after Escape and whenever the value of the project changes, the field
 * shows that value again.
 */
function LengthField({ field }: { field: InfoboxLengthField }) {
  const noteId = useId();
  const shownText = field.format.text(field.value);
  // What is typed; `null` while the field shows the value of the project.
  const [draft, setDraft] = useState<string | null>(null);
  const [lastShown, setLastShown] = useState(shownText);
  if (lastShown !== shownText) {
    setLastShown(shownText);
    setDraft(null);
  }
  // While a commit is on its way, so that Enter and then leaving the field send it once.
  const committing = useRef(false);
  const text = draft ?? shownText;
  const typed = draft === null ? field.value : field.format.parse(text);
  const metres = typed === null ? null : Math.round(typed * 1000) / 1000 + 0;
  const valid =
    metres !== null && (field.allows?.(metres) ?? (field.signed === true || metres > 0));

  async function commit() {
    if (draft === null || committing.current || field.readOnly === true) {
      return;
    }
    if (!valid) {
      return;
    }
    if (metres === field.value) {
      setDraft(null);
      return;
    }
    committing.current = true;
    try {
      await field.onCommit(metres);
    } finally {
      committing.current = false;
      setDraft(null);
    }
  }

  return (
    <label className="infobox-field">
      <span className="infobox-label">{field.label}</span>
      <CommitInput
        className="infobox-length"
        inputMode="decimal"
        aria-label={field.label}
        aria-invalid={!valid}
        aria-describedby={field.note === undefined ? undefined : noteId}
        readOnly={field.readOnly}
        title={field.note}
        value={text}
        onChange={(event) => {
          if (field.readOnly !== true) {
            setDraft(event.target.value);
          }
        }}
        onEnter={() => void commit()}
        onLeave={() => void commit()}
        onEscape={() => setDraft(null)}
      />
      <span className="infobox-unit">{field.format.symbol}</span>
      {field.note === undefined ? null : (
        <span id={noteId} hidden>
          {field.note}
        </span>
      )}
    </label>
  );
}

/**
 * A value with a button that switches it to the next one, once at a time; greyed out with
 * `readOnly`.
 */
function CycleField({ field }: { field: InfoboxCycleField }) {
  const labelId = useId();
  const switching = useRef(false);
  async function next() {
    if (switching.current) {
      return;
    }
    switching.current = true;
    try {
      await field.onNext();
    } finally {
      switching.current = false;
    }
  }
  return (
    <div className="infobox-field" role="group" aria-labelledby={labelId}>
      <span className="infobox-label" id={labelId}>
        {field.label}
      </span>
      <output className="infobox-value">{field.value}</output>
      <button
        type="button"
        className="infobox-next"
        aria-label={`${field.label} weiterschalten`}
        title={`${field.label} weiterschalten`}
        disabled={field.readOnly}
        onClick={() => void next()}
      >
        ↻
      </button>
    </div>
  );
}

/**
 * The options of `field` with the symbol each has, `undefined` unless every one of them (and at
 * least one) has one; only then the field is a group of symbol buttons (#273).
 */
function symbolOptions(
  field: InfoboxChoiceField,
): readonly { value: string; label: string; icon: ActionIcon }[] | undefined {
  const symbols: { value: string; label: string; icon: ActionIcon }[] = [];
  for (const { value, label, icon } of field.options) {
    if (icon === undefined) {
      return undefined;
    }
    symbols.push({ value, label, icon });
  }
  return symbols.length > 0 ? symbols : undefined;
}

/**
 * One of the options to choose. The chosen one shows until `onChoose` settles, and nothing
 * more is chosen meanwhile; then, and whenever the value of the project changes, the field
 * shows that value again. A value of the project that is no option shows as an empty entry.
 * Options with a preview make it the choice with preview of the parameter list (#186).
 * A field with `readOnly` is greyed out and only shows its value, `note` as its title.
 */
function ChoiceField({ field }: { field: InfoboxChoiceField }) {
  const noteId = useId();
  // What was chosen; `null` while the field shows the value of the project.
  const [chosen, setChosen] = useState<string | null>(null);
  const [lastShown, setLastShown] = useState(field.value);
  if (lastShown !== field.value) {
    setLastShown(field.value);
    setChosen(null);
  }
  const choosing = useRef(false);
  async function choose(value: string) {
    if (choosing.current || value === field.value) {
      return;
    }
    choosing.current = true;
    setChosen(value);
    try {
      await field.onChoose(value);
    } finally {
      choosing.current = false;
      setChosen(null);
    }
  }
  const known = field.options.some((option) => option.value === field.value);
  const symbols = symbolOptions(field);
  if (symbols !== undefined) {
    const shown = chosen ?? field.value;
    return (
      <div
        className="infobox-field infobox-symbols"
        role="group"
        aria-label={field.label}
        aria-describedby={field.note === undefined ? undefined : noteId}
        title={field.note}
      >
        <span className="infobox-label" aria-hidden="true">
          {field.label}
        </span>
        {symbols.map((option) => (
          <SymbolButton
            key={option.value}
            icon={option.icon}
            name={option.label}
            size={16}
            className="btn infobox-symbol"
            pressed={option.value === shown}
            disabled={field.readOnly}
            onClick={() => void choose(option.value)}
          />
        ))}
        {field.note === undefined ? null : (
          <span id={noteId} hidden>
            {field.note}
          </span>
        )}
      </div>
    );
  }
  if (field.options.some((option) => option.preview !== undefined)) {
    const options = field.options.map((option) => ({ ...option, preview: option.preview ?? null }));
    return (
      <label className="infobox-field" title={field.note}>
        <span className="infobox-label">{field.label}</span>
        <PreviewSelect
          className="field-input infobox-choice"
          label={field.label}
          describedBy={field.note === undefined ? undefined : noteId}
          value={chosen ?? field.value}
          options={known ? options : [{ value: field.value, label: "–", preview: null }, ...options]}
          onChoose={(value) => void choose(value)}
        />
        {field.note === undefined ? null : (
          <span id={noteId} hidden>
            {field.note}
          </span>
        )}
      </label>
    );
  }
  return (
    <label className="infobox-field">
      <span className="infobox-label">{field.label}</span>
      <select
        className="field-input infobox-choice"
        aria-label={field.label}
        aria-describedby={field.note === undefined ? undefined : noteId}
        disabled={field.readOnly}
        title={field.note}
        value={chosen ?? field.value}
        onChange={(event) => void choose(event.target.value)}
      >
        {known ? null : <option value={field.value}>–</option>}
        {field.options.map((option) => (
          <option key={option.value} value={option.value}>
            {option.label}
          </option>
        ))}
      </select>
      {field.note === undefined ? null : (
        <span id={noteId} hidden>
          {field.note}
        </span>
      )}
    </label>
  );
}

/**
 * Links side by side after their label, e.g. the issues of the selected component (#413): a
 * group named by the label, a button per link; a faded one says its note in its name.
 */
function LinksField({ field }: { field: InfoboxLinksField }) {
  return (
    <div className="infobox-field infobox-links" role="group" aria-label={field.label}>
      <span className="infobox-label" aria-hidden="true">
        {field.label}
      </span>
      {field.links.map((link) => {
        const name = link.note === undefined ? link.text : `${link.text} (${link.note})`;
        return (
          <button
            key={link.key}
            type="button"
            className={link.faded === true ? "infobox-link infobox-link-faded" : "infobox-link"}
            aria-label={name}
            title={name}
            onClick={() => field.onOpen(link.key)}
          >
            {link.text}
          </button>
        );
      })}
    </div>
  );
}

/** A text that is only shown after its label, e.g. the ID a component had before (#461). */
function TextField({ field }: { field: InfoboxTextField }) {
  return (
    <div className="infobox-field infobox-text" role="group" aria-label={field.label}>
      <span className="infobox-label" aria-hidden="true">
        {field.label}
      </span>
      <span className="infobox-value" title={field.note}>
        {field.value}
      </span>
    </div>
  );
}

/**
 * The view of each kind of infobox field; a new kind needs one here and its handling in
 * `infoboxKinds.ts`.
 */
const FIELD_VIEWS: {
  readonly [K in InfoboxFieldKind]: ComponentType<{ field: InfoboxFieldOf<K> }>;
} = {
  length: LengthField,
  cycle: CycleField,
  choice: ChoiceField,
  links: LinksField,
  text: TextField,
};
