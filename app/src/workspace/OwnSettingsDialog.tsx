import { useEffect, useState, type FormEvent } from "react";

import type {
  CadAttributeKind,
  CadAttributeList,
  ObjectParameter,
  ParameterDefinition,
  ParameterSetting,
  ProjectSavedView,
  ProjectUnits,
} from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import { useDialogFor, useLayoutContract } from "../layout/contract";
import { LockableButton } from "./LockableButton";
import { changedSettings, initialForm, type ParameterForm } from "./ParameterForm";
import { ParameterList } from "./ParameterList";
import { RenovationFilterPreview } from "./RenovationFilterPreview";
import { OWN_KINDS, ownSettingsOf, type OwnKind } from "./SavedViews";
import type { SavedViewAnswers } from "./SavedViewSaving";
import { HeldUnits, useUnits } from "./Units";
import "./AttributeEditor.css";
import "./AttributeList.css";

/** The id of the dialog „Eigene Einstellungen“ (#594) with the layout contract. */
export const OWN_SETTINGS_DIALOG = "own-settings";

/** What a dialog of the own values is opened for: those of `kind` of `savedView`. */
export interface OwnSettingsTarget {
  readonly savedView: ProjectSavedView;
  readonly kind: OwnKind;
}

/**
 * Registers the dialog „Eigene Einstellungen“ as {@link OWN_SETTINGS_DIALOG} while the calling
 * component is mounted; the function returned opens it. The state it leads to goes to `onChanged`.
 */
export function useOwnSettingsDialog({
  onChanged,
}: Pick<SavedViewAnswers, "onChanged">): (target: OwnSettingsTarget) => void {
  return useDialogFor<OwnSettingsTarget | undefined>({
    id: OWN_SETTINGS_DIALOG,
    title: "Eigene Einstellungen",
    component: (target) =>
      target === undefined ? (
        <></>
      ) : (
        <HeldUnits>
          <OwnSettingsDialog target={target} onChanged={onChanged} />
        </HeldUnits>
      ),
  });
}

/** An entry as the dialog holds it until OK: the values it opened with and what its fields hold. */
interface Draft {
  readonly key: number;
  readonly values: readonly ObjectParameter[];
  readonly form: ParameterForm;
}

/**
 * The dialog „Eigene Einstellungen“ (#594): the own values of a Saved View in the fields of the
 * editor of such an entry, without a name; for the Override-Regeln their list in the order they
 * draw, with „Neu“, „Duplizieren“, „Löschen“, „nach oben“ and „nach unten“, and the fields of the
 * one chosen. OK shows the Saved View with them, unsaved until „Speichern“; without a change it only
 * closes. No entry of the project changes. OK is greyed out while a field holds no valid value or a
 * rule has no name; what the core refuses stays in the dialog, open with its message.
 */
function OwnSettingsDialog({
  target: { savedView, kind },
  onChanged,
}: { target: OwnSettingsTarget } & Pick<SavedViewAnswers, "onChanged">) {
  const backend = useBackend();
  const contract = useLayoutContract();
  const units = useUnits();
  const [list, setList] = useState<CadAttributeList | null>(null);
  const [drafts, setDrafts] = useState<readonly Draft[]>([]);
  // The key of the draft whose fields show, and that of the next new one.
  const [selected, setSelected] = useState(0);
  const [nextKey, setNextKey] = useState(0);
  // Why the core did not take them, until the next try.
  const [refusal, setRefusal] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  // The own values as the dialog opened.
  const [own] = useState(() => ownSettingsOf(savedView.shown, kind)?.entries ?? []);
  const isRules = kind === "overrideRule";
  const parameters = parametersOf(list, kind);

  useEffect(() => {
    let current = true;
    void backend.cadAttributes().then((attributes) => {
      if (!current) {
        return;
      }
      if (attributes.status === "error") {
        setRefusal(attributes.error.message);
        return;
      }
      const loaded = attributes.data.find((candidate) => candidate.kind === kind) ?? null;
      setList(loaded);
      setDrafts(
        own.map((entry, key) => {
          const values = entry.map((setting) => ({ ...setting, varied: false }));
          return { key, values, form: initialForm(parametersOf(loaded, kind), values, units) };
        }),
      );
      setNextKey(own.length);
    });
    return () => {
      current = false;
    };
  }, [backend, kind, own, units]);

  const chosen = drafts.find(({ key }) => key === selected) ?? null;
  const entries = isRules
    ? allSettings(parameters, drafts, units)
    : changesOf(parameters, drafts, units);
  const close = () => contract.closeDialog(OWN_SETTINGS_DIALOG);

  /** Adds a new rule with `form` after the others, so that it wins, and chooses it. */
  const add = (form: ParameterForm) => {
    setDrafts([...drafts, { key: nextKey, values: [], form }]);
    setSelected(nextKey);
    setNextKey(nextKey + 1);
  };
  const remove = (draft: Draft) => {
    const rest = drafts.filter((other) => other !== draft);
    setDrafts(rest);
    setSelected(rest[Math.min(drafts.indexOf(draft), rest.length - 1)]?.key ?? 0);
  };
  /** Moves the rule `draft` by `step` places. */
  const move = (draft: Draft, step: 1 | -1) => {
    const next = drafts.filter((other) => other !== draft);
    next.splice(drafts.indexOf(draft) + step, 0, draft);
    setDrafts(next);
  };

  async function confirm(event: FormEvent) {
    event.preventDefault();
    if (busy || entries === null) {
      return;
    }
    if (!isRules && entries[0]?.length === 0) {
      close();
      return;
    }
    setBusy(true);
    setRefusal(null);
    try {
      const result = await backend.changeSavedView(savedView.id, [
        { setting: "own", kind, entries },
      ]);
      if (result.status === "error") {
        setRefusal(result.error.message);
        return;
      }
      close();
      onChanged(result.data);
    } finally {
      setBusy(false);
    }
  }

  const fields =
    chosen === null || list === null ? null : (
      <>
        <ParameterList
          parameters={parameters}
          values={chosen.values}
          form={chosen.form}
          onEdit={(key, text) =>
            setDrafts((current) =>
              current.map((draft) =>
                draft.key === chosen.key
                  ? { ...draft, form: { ...draft.form, [key]: text } }
                  : draft,
              ),
            )
          }
        />
        {kind !== "renovationFilter" ? null : (
          <RenovationFilterPreview parameters={parameters} form={chosen.form} />
        )}
      </>
    );
  const index = chosen === null ? -1 : drafts.indexOf(chosen);

  return (
    <form className="dialog-form attribute-form" onSubmit={(event) => void confirm(event)}>
      <p className="dialog-note">
        {`${OWN_KINDS[kind]} nur für die Saved View ${savedView.name || savedView.id}. Im Projekt ändert sich kein Eintrag.`}
      </p>
      {!isRules ? (
        fields
      ) : (
        <div className="attribute-editor">
          <div className="attribute-entries">
            <ul className="attribute-list" role="listbox" aria-label="Eigene Regeln">
              {drafts.map((draft) => (
                <li
                  key={draft.key}
                  role="option"
                  aria-selected={draft.key === selected}
                  className="attribute-item"
                  onClick={() => setSelected(draft.key)}
                >
                  <span className="attribute-name">{draft.form.name}</span>
                </li>
              ))}
            </ul>
            <p className="dialog-note">Bei Widerspruch gewinnt die untere Regel.</p>
            <div className="attribute-buttons">
              <button
                type="button"
                className="btn"
                disabled={list === null}
                onClick={() => add(initialForm(parameters, list?.newValues ?? [], units))}
              >
                Neu
              </button>
              <button
                type="button"
                className="btn"
                disabled={chosen === null}
                onClick={() => {
                  if (chosen !== null) {
                    add({ ...chosen.form, name: `${chosen.form.name} Kopie` });
                  }
                }}
              >
                Duplizieren
              </button>
              <button
                type="button"
                className="btn"
                disabled={chosen === null}
                onClick={() => chosen !== null && remove(chosen)}
              >
                Löschen
              </button>
              <button
                type="button"
                className="btn"
                aria-label="nach oben"
                title="nach oben"
                disabled={index <= 0}
                onClick={() => chosen !== null && move(chosen, -1)}
              >
                ↑
              </button>
              <button
                type="button"
                className="btn"
                aria-label="nach unten"
                title="nach unten"
                disabled={index < 0 || index === drafts.length - 1}
                onClick={() => chosen !== null && move(chosen, 1)}
              >
                ↓
              </button>
            </div>
          </div>
          <div className="attribute-settings">{fields}</div>
        </div>
      )}
      {refusal === null ? null : (
        <p className="dialog-refusal" role="alert">
          {refusal}
        </p>
      )}
      <div className="dialog-buttons">
        <LockableButton
          type="submit"
          className="btn primary"
          disabled={busy || list === null || entries === null}
        >
          OK
        </LockableButton>
        <button type="button" className="btn" onClick={close}>
          Abbrechen
        </button>
      </div>
    </form>
  );
}

/** The parameters of own values of `kind` in `list`: of the entries, only a rule has a name. */
function parametersOf(
  list: CadAttributeList | null,
  kind: CadAttributeKind,
): readonly ParameterDefinition[] {
  return (list?.parameters ?? []).filter(({ key }) => kind === "overrideRule" || key !== "name");
}

/** The changed values of the one combination; `null` while a field holds no valid value. */
function changesOf(
  parameters: readonly ParameterDefinition[],
  drafts: readonly Draft[],
  units: ProjectUnits,
): ParameterSetting[][] | null {
  const changes = drafts.map(({ values, form }) =>
    changedSettings(parameters, values, form, units),
  );
  return changes.every((settings) => settings !== null) ? changes : null;
}

/** All values of each rule; `null` while one has no name or a field holds no valid value. */
function allSettings(
  parameters: readonly ParameterDefinition[],
  drafts: readonly Draft[],
  units: ProjectUnits,
): ParameterSetting[][] | null {
  if (drafts.some(({ form }) => (form.name ?? "").trim() === "")) {
    return null;
  }
  // Without the values before, every field counts as changed.
  return changesOf(
    parameters,
    drafts.map((draft) => ({ ...draft, values: [] })),
    units,
  );
}
