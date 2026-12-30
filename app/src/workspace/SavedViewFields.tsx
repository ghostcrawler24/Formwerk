import type { ReactNode } from "react";

import { useBackend, useLockReason } from "../backend/BackendContext";
import type {
  ProjectSavedView,
  ProjectState,
  SavedViewSetting,
  ViewRegion,
} from "../backend/BackendClient";
import { SymbolButton } from "../layout/SymbolButton";
import { paperScaleOptions } from "./PaperScales";
import { OverrideRulesList, OwnOverrideRules } from "./OverrideRulesList";
import { useOwnSettingsDialog } from "./OwnSettingsDialog";
import { useSaveAsCombinationDialog } from "./SaveAsCombinationDialog";
import type { SavedViewAnswers } from "./SavedViewSaving";
import {
  combinationSetting,
  DISPLAY_STYLES,
  OWN_KINDS,
  ownRuleNames,
  ownSettingsOf,
  shownCombination,
  shownLayerCombination,
  shownStyle,
  type OwnKind,
} from "./SavedViews";
import { lengthWithSymbol, useUnits } from "./Units";
import { OWN, OWN_SETTINGS } from "./ViewChoice";
import "./SavedViewFields.css";

/** The value of the choice for no Layer Combination. */
const AS_IN_PROJECT = "";

/**
 * The settings of `savedView` in the Navigator (#583), as it is shown now: the region, the scale,
 * the Pen Set and the Layer Combination of `project` (#599), whose first choice is none: the
 * Layers as they are. It changes no Layer; „Anwenden“ in the panel „Ebenen“ does. Then the
 * Umbau-Filter, the Modellansichtsoptionen, the style and the Override-Regeln in their order
 * (#593). `shownRegion` gives the region its tab shows, `null` while that is not in front (#584).
 * Another value goes to `onSet` and is unsaved until „Speichern“; its tab, if it is open, shows it
 * at once.
 *
 * Instead of an entry it can have own values (#594): „Eigene Einstellungen“ beside a choice gives it
 * those it is shown with, an Undo Step; „Bearbeiten…“ and „Als Kombination speichern…“ then stand
 * there, and choosing an entry leaves them. The answers of these go to `answers`. Locked while a
 * long action runs.
 */
export function SavedViewFields({
  project,
  savedView,
  shownRegion,
  onSet,
  answers,
}: {
  project: ProjectState;
  savedView: ProjectSavedView;
  shownRegion: (() => ViewRegion | null) | null;
  onSet: (setting: SavedViewSetting) => Promise<void>;
  answers: SavedViewAnswers;
}) {
  const { saved, shown } = savedView;
  const backend = useBackend();
  const edit = useOwnSettingsDialog(answers);
  const saveAs = useSaveAsCombinationDialog(answers.handleChange);
  const ownRules = ownRuleNames(shown);
  const ownButtons = (kind: OwnKind) => (
    <OwnButtons
      kind={kind}
      own={ownSettingsOf(shown, kind) !== undefined}
      nothingToSave={kind === "overrideRule" && ownRules?.length === 0}
      onUse={() => void backend.useOwnSettings(savedView.id, kind).then(answers.handleChange)}
      onEdit={() => edit({ savedView, kind })}
      onSaveAs={() => saveAs({ savedView, kind })}
    />
  );
  return (
    <div className="saved-view-fields">
      <Region region={shown.region ?? null} shownRegion={shownRegion} onSet={onSet} />
      <Choice
        label="Maßstab"
        value={String(shown.scale)}
        options={paperScaleOptions(shown.scale)}
        onChoose={(value) => onSet({ setting: "scale", value: Number(value) })}
      />
      <Choice
        label="Stiftset"
        own={ownSettingsOf(shown, "penSet") !== undefined}
        buttons={ownButtons("penSet")}
        value={shownCombination(project, "penSet", shown)}
        options={(project.penSets ?? []).map(({ id, name }) => ({ value: id, label: name }))}
        onChoose={(penSetId) => onSet(combinationSetting(project, "penSet", saved, penSetId))}
      />
      <Choice
        label="Layer-Kombination"
        own={ownSettingsOf(shown, "layerCombination") !== undefined}
        buttons={ownButtons("layerCombination")}
        value={shownLayerCombination(project, shown) ?? AS_IN_PROJECT}
        options={[
          { value: AS_IN_PROJECT, label: "keine (Layer wie im Projekt)" },
          ...(project.layerCombinations ?? []).map(({ id, name }) => ({ value: id, label: name })),
        ]}
        onChoose={(value) =>
          onSet({
            setting: "combination",
            kind: "layerCombination",
            id: value === AS_IN_PROJECT ? null : value,
          })
        }
      />
      <Choice
        label="Umbau-Filter"
        own={ownSettingsOf(shown, "renovationFilter") !== undefined}
        buttons={ownButtons("renovationFilter")}
        value={shownCombination(project, "renovationFilter", shown)}
        options={namesOf(project.renovationFilters)}
        onChoose={(id) => onSet(combinationSetting(project, "renovationFilter", saved, id))}
      />
      <Choice
        label="Optionen"
        title="Modellansichtsoptionen"
        own={ownSettingsOf(shown, "modelViewOptions") !== undefined}
        buttons={ownButtons("modelViewOptions")}
        value={shownCombination(project, "modelViewOptions", shown)}
        options={namesOf(project.modelViewOptions)}
        onChoose={(id) => onSet(combinationSetting(project, "modelViewOptions", saved, id))}
      />
      <Choice
        label="Stil"
        value={shownStyle(shown)}
        options={DISPLAY_STYLES}
        onChoose={(value) => onSet({ setting: "style", value })}
      />
      <div className="saved-view-rules" role="group" aria-label="Override-Regeln">
        <span className="saved-view-rules-head">
          <span className="saved-view-field-label">
            {ownRules === null ? "Override-Regeln" : "Eigene Override-Regeln"}
          </span>
          {ownButtons("overrideRule")}
        </span>
        {ownRules === null ? (
          <OverrideRulesList
            key={savedView.id}
            rules={project.overrideRules ?? []}
            active={shown.overrideRules ?? []}
            onChange={(ids) => onSet({ setting: "overrideRules", ids: [...ids] })}
          />
        ) : (
          <OwnOverrideRules
            names={ownRules}
            onLeave={() => void onSet({ setting: "overrideRules", ids: [] })}
          />
        )}
      </div>
    </div>
  );
}

/**
 * Beside what a Saved View names of `kind` (#594): „Eigene Einstellungen“, or while it has `own`
 * values „Bearbeiten…“ and „Als Kombination speichern…“, the latter not with `nothingToSave`.
 */
function OwnButtons({
  kind,
  own,
  nothingToSave,
  onUse,
  onEdit,
  onSaveAs,
}: {
  kind: OwnKind;
  own: boolean;
  nothingToSave: boolean;
  onUse: () => void;
  onEdit: () => void;
  onSaveAs: () => void;
}) {
  const locked = useLockReason();
  const label = OWN_KINDS[kind];
  const button = { size: 16, className: "navigator-action" } as const;
  return own ? (
    <>
      <SymbolButton
        {...button}
        icon="edit"
        name={`${label}: Eigene Einstellungen bearbeiten…`}
        impossible={locked}
        onClick={onEdit}
      />
      <SymbolButton
        {...button}
        icon="save-as-type"
        name={`${label}: Als Kombination speichern…`}
        impossible={locked ?? (nothingToSave ? "Es gibt keine eigene Regel" : null)}
        onClick={onSaveAs}
      />
    </>
  ) : (
    <SymbolButton
      {...button}
      icon="copy"
      name={`${label}: Eigene Einstellungen`}
      title={locked ?? `${label}: Eigene Einstellungen nur für diese Saved View, mit den Werten von jetzt`}
      impossible={locked}
      onClick={onUse}
    />
  );
}

/**
 * The region (Ausschnitt, #584): how wide it is, or that the whole plan shows. „Ausschnitt
 * übernehmen“ sets the one `shownRegion` gives, „Ganzen Grundriss zeigen“ takes it away.
 */
function Region({
  region,
  shownRegion,
  onSet,
}: {
  region: ViewRegion | null;
  shownRegion: (() => ViewRegion | null) | null;
  onSet: (setting: SavedViewSetting) => Promise<void>;
}) {
  const locked = useLockReason();
  const units = useUnits();
  const take = () => {
    const value = shownRegion?.() ?? null;
    if (value !== null) {
      void onSet({ setting: "region", value });
    }
  };
  return (
    <div className="saved-view-field" role="group" aria-label="Ausschnitt">
      <span className="saved-view-field-label">Ausschnitt</span>
      <span className="saved-view-region">
        <span className="saved-view-region-text">
          {region === null ? "Ganzer Grundriss" : `${lengthWithSymbol(region.width, units)} breit`}
        </span>
        <SymbolButton
          icon="take-region"
          name="Ausschnitt übernehmen"
          size={16}
          className="navigator-action"
          impossible={
            locked ??
            (shownRegion === null ? "Dazu die Saved View öffnen und erst ihren Tab zeigen" : null)
          }
          onClick={take}
        />
        <SymbolButton
          icon="whole-plan"
          name="Ganzen Grundriss zeigen"
          size={16}
          className="navigator-action"
          impossible={locked ?? (region === null ? "Sie zeigt schon den ganzen Grundriss" : null)}
          onClick={() => void onSet({ setting: "region", value: null })}
        />
      </span>
    </div>
  );
}

/** The `entries` of the project to choose from by name. */
function namesOf(
  entries: readonly { readonly id: string; readonly name: string }[] = [],
): readonly { readonly value: string; readonly label: string }[] {
  return entries.map(({ id, name }) => ({ value: id, label: name }));
}

/**
 * A field with its `label` and the choice among `options`, `value` the one that counts; `title` is
 * its whole name where the label is short. While it has `own` values instead (#594), it shows „Eigene
 * Einstellungen“; `buttons` stand behind it.
 */
function Choice<Value extends string>({
  label,
  title,
  value,
  options,
  own = false,
  buttons = null,
  onChoose,
}: {
  label: string;
  title?: string;
  value: Value;
  options: readonly { readonly value: Value; readonly label: string }[];
  own?: boolean;
  buttons?: ReactNode;
  onChoose: (value: Value) => void;
}) {
  const locked = useLockReason();
  const field = (
    <label className="saved-view-field">
      <span className="saved-view-field-label">{label}</span>
      <select
        className="field-input"
        value={own ? OWN : value}
        disabled={locked !== null}
        aria-label={title}
        title={locked ?? title}
        onChange={(event) => onChoose(event.target.value as Value)}
      >
        {own ? <option value={OWN}>{OWN_SETTINGS}</option> : null}
        {options.map((option) => (
          <option key={option.value} value={option.value}>
            {option.label}
          </option>
        ))}
      </select>
    </label>
  );
  return buttons === null ? (
    field
  ) : (
    <div className="saved-view-choice">
      {field}
      <span className="saved-view-choice-buttons">{buttons}</span>
    </div>
  );
}
