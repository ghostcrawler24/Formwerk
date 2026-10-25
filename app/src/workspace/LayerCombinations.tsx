import { useEffect, useRef, useState, type FormEvent } from "react";

import type {
  CadAttributeEdit,
  CadAttributeList,
  ChangeStatus,
  ParameterSetting,
} from "../backend/BackendClient";
import type { PanelLayer } from "./LayerTree";
import { valueOf } from "./ParameterForm";
import "./LayerCombinations.css";

/** The Undo Step of „Anwenden“. */
const APPLY_COMBINATION = "Layer-Kombination anwenden";

/** The Undo Step of „Als Kombination speichern…“ and of „Aktualisieren“. */
const SAVE_COMBINATION = "Layer-Kombination speichern";

/** The values of a Layer that a Layer Combination holds, by the key of its field. */
const LAYER_VALUES = ["visible", "locked", "wireframe", "intersectionGroup"] as const;

type LayerValue = (typeof LAYER_VALUES)[number];

/**
 * A Layer as a combination names it: its ID and the values it gives it; a value the entry
 * does not hold as a switch or a number is missing and left alone.
 */
interface CombinationLayer {
  readonly layerRef: string;
  readonly values: Partial<Record<LayerValue, boolean | number>>;
}

/** A Layer Combination of `cadAttributes`: its ID, its name and the Layers it names. */
interface PanelCombination {
  readonly id: string;
  readonly name: string;
  readonly layers: readonly CombinationLayer[];
}

/**
 * The part „Layer-Kombinationen“ of the panel „Ebenen“ (#176), below the tree: the Layer
 * Combinations of the project by name, of which a click chooses one, and which of them fit
 * the Layers as they are („keine“ if none does). A combination fits if it names at least one
 * Layer of the project and each of them has its values; the Layers it does not name, or
 * that the project lacks, do not count.
 *
 * „Anwenden“ gives each Layer the chosen combination names the values it holds, in one
 * change with an edit per Layer that differs and only what differs (Undo Step
 * „Layer-Kombination anwenden“); the other Layers stay. „Aktualisieren“ overwrites the chosen
 * combination with the state of every Layer, „Als Kombination speichern…“ asks for a name
 * and saves that state as a new one; both are the Undo Step „Layer-Kombination speichern“.
 * The name is taken without spaces around it; empty, „Speichern“ is greyed out, and Escape
 * or „Abbrechen“ asks no more.
 *
 * `list` are the combinations of `cadAttributes`, `layers` the Layers of the panel; `send`
 * sends a change as „Attribute ändern“ under the name of its Undo Step.
 */
export function LayerCombinations({
  list,
  layers,
  send,
}: {
  list: CadAttributeList | undefined;
  layers: readonly PanelLayer[];
  send: (edits: CadAttributeEdit[], stepName: string) => Promise<ChangeStatus | null>;
}) {
  const combinations = panelCombinations(list);
  const [chosenId, setChosenId] = useState<string | null>(null);
  const chosen = combinations.find((combination) => combination.id === chosenId) ?? null;
  // The name typed for a new combination; `null` while the panel asks for none.
  const [name, setName] = useState<string | null>(null);
  const fitting = combinations
    .filter((combination) => fits(combination, layers))
    .map((combination) => combination.name);

  async function save(event: FormEvent) {
    event.preventDefault();
    const trimmed = name?.trim() ?? "";
    if (trimmed === "") {
      return;
    }
    const edit: CadAttributeEdit = {
      action: "create",
      kind: "layerCombination",
      settings: [
        { key: "name", value: trimmed },
        { key: "layers", value: stateRows(layers) },
      ],
    };
    if ((await send([edit], SAVE_COMBINATION)) === "accepted") {
      setName(null);
    }
  }

  return (
    <section className="layer-combinations" aria-label="Layer-Kombinationen">
      <div className="layer-combinations-head">
        <span className="layer-combinations-title">Layer-Kombinationen</span>
        <output
          className="layer-combinations-fitting"
          aria-label="Passende Layer-Kombination"
          title="Passt zum aktuellen Stand der Layer"
        >
          {fitting.length === 0 ? "keine" : fitting.join(", ")}
        </output>
      </div>
      <ul className="layer-combination-list" role="listbox" aria-label="Layer-Kombinationen">
        {combinations.map((combination) => (
          <li
            key={combination.id}
            role="option"
            tabIndex={0}
            aria-selected={combination.id === chosenId}
            className="layer-combination"
            onClick={() => setChosenId(combination.id)}
            onKeyDown={(event) => {
              if (event.key === "Enter" || event.key === " ") {
                event.preventDefault();
                setChosenId(combination.id);
              }
            }}
          >
            {combination.name}
          </li>
        ))}
      </ul>
      <div className="layers-buttons">
        <button
          type="button"
          className="btn"
          disabled={chosen === null}
          title="Den Layern der gewählten Kombination ihre Werte geben"
          onClick={() => {
            if (chosen !== null) {
              void send(applyEdits(chosen, layers), APPLY_COMBINATION);
            }
          }}
        >
          Anwenden
        </button>
        <button
          type="button"
          className="btn"
          disabled={chosen === null}
          title="Die gewählte Kombination mit dem aktuellen Stand der Layer überschreiben"
          onClick={() => {
            if (chosen !== null) {
              void send(
                [
                  {
                    action: "change",
                    id: chosen.id,
                    settings: [{ key: "layers", value: stateRows(layers) }],
                  },
                ],
                SAVE_COMBINATION,
              );
            }
          }}
        >
          Aktualisieren
        </button>
        <button type="button" className="btn" onClick={() => setName("")}>
          Als Kombination speichern…
        </button>
      </div>
      {name === null ? null : (
        <NameForm
          name={name}
          onName={setName}
          onSave={(event) => void save(event)}
          onCancel={() => setName(null)}
        />
      )}
    </section>
  );
}

/** The name of a new combination, focused as it appears. */
function NameForm({
  name,
  onName,
  onSave,
  onCancel,
}: {
  name: string;
  onName: (name: string) => void;
  onSave: (event: FormEvent) => void;
  onCancel: () => void;
}) {
  const field = useRef<HTMLInputElement>(null);
  useEffect(() => field.current?.focus(), []);
  return (
    <form className="layer-combination-name" onSubmit={onSave}>
      <input
        ref={field}
        className="field-input"
        type="text"
        aria-label="Name der Layer-Kombination"
        placeholder="Name"
        value={name}
        onChange={(event) => onName(event.target.value)}
        onKeyDown={(event) => {
          if (event.key === "Escape") {
            onCancel();
          }
        }}
      />
      <button type="submit" className="btn" disabled={name.trim() === ""}>
        Speichern
      </button>
      <button type="button" className="btn" onClick={onCancel}>
        Abbrechen
      </button>
    </form>
  );
}

/** The combinations of `list` (the Layer Combinations of `cadAttributes`), in file order. */
function panelCombinations(list: CadAttributeList | undefined): PanelCombination[] {
  return (list?.entries ?? []).map((entry) => {
    const rows = valueOf(entry.values, "layers")?.value;
    return {
      id: entry.id,
      name: entry.name,
      layers: (Array.isArray(rows) ? rows : []).flatMap((row) => {
        const cell = (key: string) => valueOf(row, key)?.value;
        const layerRef = cell("layerRef");
        if (typeof layerRef !== "string") {
          return [];
        }
        const values: Partial<Record<LayerValue, boolean | number>> = {};
        for (const key of LAYER_VALUES) {
          const value = cell(key);
          if (typeof value === "boolean" || typeof value === "number") {
            values[key] = value;
          }
        }
        return [{ layerRef, values }];
      }),
    };
  });
}

/**
 * The edits that give each Layer of `layers` that `combination` names its values: one per
 * Layer that differs, with only what differs.
 */
function applyEdits(
  combination: PanelCombination,
  layers: readonly PanelLayer[],
): CadAttributeEdit[] {
  return combination.layers.flatMap(({ layerRef, values }) => {
    const layer = layers.find((candidate) => candidate.id === layerRef);
    if (layer === undefined) {
      return [];
    }
    const settings: ParameterSetting[] = LAYER_VALUES.flatMap((key) => {
      const value = values[key];
      return value === undefined || value === layer[key] ? [] : [{ key, value }];
    });
    return settings.length === 0 ? [] : [{ action: "change" as const, id: layer.id, settings }];
  });
}

/** Whether `combination` names a Layer of `layers` and each of them has its values. */
function fits(combination: PanelCombination, layers: readonly PanelLayer[]): boolean {
  const named = combination.layers.some(({ layerRef }) =>
    layers.some((layer) => layer.id === layerRef),
  );
  return named && applyEdits(combination, layers).length === 0;
}

/** The rows of a combination with the state of each of `layers`, in their order. */
function stateRows(layers: readonly PanelLayer[]): ParameterSetting[][] {
  return layers.map((layer) => [
    { key: "layerRef", value: layer.id },
    ...LAYER_VALUES.map((key) => ({ key, value: layer[key] })),
  ]);
}
