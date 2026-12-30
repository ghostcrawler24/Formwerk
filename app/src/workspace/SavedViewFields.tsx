import { useLockReason } from "../backend/BackendContext";
import type {
  ProjectSavedView,
  ProjectState,
  SavedViewSetting,
  ViewRegion,
} from "../backend/BackendClient";
import { SymbolButton } from "../layout/SymbolButton";
import { paperScaleOptions } from "./PaperScales";
import { OverrideRulesList } from "./OverrideRulesChoice";
import {
  combinationSetting,
  DISPLAY_STYLES,
  shownCombination,
  shownLayerCombination,
  shownStyle,
} from "./SavedViews";
import { lengthWithSymbol, useUnits } from "./Units";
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
 * at once. Locked while a long action runs.
 */
export function SavedViewFields({
  project,
  savedView,
  shownRegion,
  onSet,
}: {
  project: ProjectState;
  savedView: ProjectSavedView;
  shownRegion: (() => ViewRegion | null) | null;
  onSet: (setting: SavedViewSetting) => Promise<void>;
}) {
  const { saved, shown } = savedView;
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
        value={shownCombination(project, "penSet", shown)}
        options={(project.penSets ?? []).map(({ id, name }) => ({ value: id, label: name }))}
        onChoose={(penSetId) => onSet(combinationSetting(project, "penSet", saved, penSetId))}
      />
      <Choice
        label="Layer-Kombination"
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
        value={shownCombination(project, "renovationFilter", shown)}
        options={namesOf(project.renovationFilters)}
        onChoose={(id) => onSet(combinationSetting(project, "renovationFilter", saved, id))}
      />
      <Choice
        label="Optionen"
        title="Modellansichtsoptionen"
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
        <span className="saved-view-field-label">Override-Regeln</span>
        <OverrideRulesList
          key={savedView.id}
          rules={project.overrideRules ?? []}
          active={shown.overrideRules ?? []}
          onChange={(ids) => onSet({ setting: "overrideRules", ids: [...ids] })}
        />
      </div>
    </div>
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
 * its whole name where the label is short.
 */
function Choice<Value extends string>({
  label,
  title,
  value,
  options,
  onChoose,
}: {
  label: string;
  title?: string;
  value: Value;
  options: readonly { readonly value: Value; readonly label: string }[];
  onChoose: (value: Value) => void;
}) {
  const locked = useLockReason();
  return (
    <label className="saved-view-field">
      <span className="saved-view-field-label">{label}</span>
      <select
        className="field-input"
        value={value}
        disabled={locked !== null}
        aria-label={title}
        title={locked ?? title}
        onChange={(event) => onChoose(event.target.value as Value)}
      >
        {options.map((option) => (
          <option key={option.value} value={option.value}>
            {option.label}
          </option>
        ))}
      </select>
    </label>
  );
}
