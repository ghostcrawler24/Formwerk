import { useLockReason } from "../backend/BackendContext";
import type { ProjectSavedView, ProjectState, SavedViewSetting } from "../backend/BackendClient";
import { paperScaleOptions } from "./PaperScales";
import { penSetSetting, shownLayerCombination, shownPenSet } from "./SavedViews";
import "./SavedViewFields.css";

/** The value of the choice for no Layer Combination. */
const AS_IN_PROJECT = "";

/**
 * The settings of `savedView` in the Navigator (#583), as it is shown now: the scale, the Pen Set
 * and the Layer Combination of `project` (#599), whose first choice is none: the Layers as they
 * are. It changes no Layer; „Anwenden“ in the panel „Ebenen“ does. Another value goes to `onSet`
 * and is unsaved until „Speichern“; its tab, if it is open, shows it at once. Locked while a long
 * action runs.
 */
export function SavedViewFields({
  project,
  savedView,
  onSet,
}: {
  project: ProjectState;
  savedView: ProjectSavedView;
  onSet: (setting: SavedViewSetting) => void;
}) {
  const { saved, shown } = savedView;
  return (
    <div className="saved-view-fields">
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
