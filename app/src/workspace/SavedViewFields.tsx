import { useLockReason } from "../backend/BackendContext";
import type {
  ProjectSavedView,
  ProjectState,
  SavedViewSetting,
  ViewRegion,
} from "../backend/BackendClient";
import { SymbolButton } from "../layout/SymbolButton";
import { paperScaleOptions } from "./PaperScales";
import { penSetSetting, shownLayerCombination, shownPenSet } from "./SavedViews";
import { lengthWithSymbol, useUnits } from "./Units";
import "./SavedViewFields.css";

/** The value of the choice for no Layer Combination. */
const AS_IN_PROJECT = "";

/**
 * The settings of `savedView` in the Navigator (#583), as it is shown now: the region, the scale,
 * the Pen Set and the Layer Combination of `project` (#599), whose first choice is none: the
 * Layers as they are. It changes no Layer; „Anwenden“ in the panel „Ebenen“ does. `shownRegion`
 * gives the region its tab shows, `null` while that is not in front (#584). Another value goes to
 * `onSet` and is unsaved until „Speichern“; its tab, if it is open, shows it at once. Locked
 * while a long action runs.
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
  onSet: (setting: SavedViewSetting) => void;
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
        value={shownPenSet(project, shown)}
        options={(project.penSets ?? []).map(({ id, name }) => ({ value: id, label: name }))}
        onChoose={(penSetId) => onSet(penSetSetting(project, saved, penSetId))}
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
  onSet: (setting: SavedViewSetting) => void;
}) {
  const locked = useLockReason();
  const units = useUnits();
  const take = () => {
    const value = shownRegion?.() ?? null;
    if (value !== null) {
      onSet({ setting: "region", value });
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
          onClick={() => onSet({ setting: "region", value: null })}
        />
      </span>
    </div>
  );
}

/** A field with its `label` and the choice among `options`, `value` the one that counts. */
function Choice({
  label,
  value,
  options,
  onChoose,
}: {
  label: string;
  value: string;
  options: readonly { readonly value: string; readonly label: string }[];
  onChoose: (value: string) => void;
}) {
  const locked = useLockReason();
  return (
    <label className="saved-view-field">
      <span className="saved-view-field-label">{label}</span>
      <select
        className="field-input"
        value={value}
        disabled={locked !== null}
        title={locked ?? undefined}
        onChange={(event) => onChoose(event.target.value)}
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
