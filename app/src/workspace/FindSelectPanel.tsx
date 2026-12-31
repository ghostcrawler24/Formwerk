import { memo, useMemo, useRef, useState } from "react";

import type {
  CadAttributeEdit,
  CadAttributeEntry,
  CadAttributeKind,
  CadAttributeList,
  Criterion,
  ParameterSetting,
  ProjectState,
  ProjectUnits,
  StoreyScene,
} from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import { LongSelect } from "../preview";
import { useAnswerEffect, useProject, useProjectStore } from "../project/ProjectContext";
import { useKeptState } from "../project/useKeptState";
import { useCadAttributeLists } from "./AttributePreviews";
import { createdIds, type ChangeHandler } from "./Changes";
import { useComponentListLoader } from "./ComponentListSource";
import { valueOf } from "./ParameterForm";
import type { SelectionUpdate } from "./Selection";
import { useCurrentSelectionTarget, type SelectionTargets } from "./SelectionTarget";
import { lengthSymbol, lengthText, parseLength, useUnits } from "./Units";
import "./FindSelectPanel.css";

/** The id of the panel *Suchen & Auswählen* in the layout contract. */
export const FIND_SELECT_PANEL = "find-select";

/** Title of the panel *Suchen & Auswählen*. */
export const FIND_SELECT_TITLE = "Suchen & Auswählen";

/** The fields of a criterion (see `Criterion` in the kernel). */
type CriterionField =
  | "type"
  | "layer"
  | "assembly"
  | "buildingMaterial"
  | "storey"
  | "height"
  | "thickness"
  | "name"
  | "renovationStatus"
  | "function"
  | "windowType"
  | "doorType"
  | "typeRef"
  | "host"
  | "block"
  | "id"
  | "part";

/** The operators of a criterion. */
type CriterionOperator = "is" | "isNot" | "lessThan" | "greaterThan" | "contains";

/**
 * What the value of a field is: a type, an entry of a kind of CAD Attribute (or none), a
 * Storey, a length in the units of the project or a text.
 */
type ValueKind =
  | { readonly kind: "type" }
  | { readonly kind: "attribute"; readonly attribute: CadAttributeKind }
  | { readonly kind: "openingType" }
  | { readonly kind: "host" }
  | { readonly kind: "block" }
  | { readonly kind: "storey" }
  | { readonly kind: "status" }
  | { readonly kind: "function" }
  | { readonly kind: "length" }
  | { readonly kind: "text" }
  | { readonly kind: "part" };

/** The fields in the order the panel offers them, with their names, operators and values. */
const FIELDS: readonly {
  readonly field: CriterionField;
  readonly label: string;
  readonly operators: readonly CriterionOperator[];
  readonly value: ValueKind;
}[] = [
  { field: "type", label: "Typ", operators: ["is", "isNot"], value: { kind: "type" } },
  {
    field: "layer",
    label: "Layer",
    operators: ["is", "isNot"],
    value: { kind: "attribute", attribute: "layer" },
  },
  {
    field: "assembly",
    label: "Aufbau",
    operators: ["is", "isNot"],
    value: { kind: "attribute", attribute: "assembly" },
  },
  {
    field: "buildingMaterial",
    label: "Baustoff",
    operators: ["is", "isNot"],
    value: { kind: "attribute", attribute: "buildingMaterial" },
  },
  { field: "storey", label: "Geschoss", operators: ["is", "isNot"], value: { kind: "storey" } },
  {
    field: "height",
    label: "Höhe",
    operators: ["is", "isNot", "lessThan", "greaterThan"],
    value: { kind: "length" },
  },
  {
    field: "thickness",
    label: "Dicke",
    operators: ["is", "isNot", "lessThan", "greaterThan"],
    value: { kind: "length" },
  },
  { field: "name", label: "Name", operators: ["is", "isNot", "contains"], value: { kind: "text" } },
  {
    field: "renovationStatus",
    label: "Umbau-Status",
    operators: ["is", "isNot"],
    value: { kind: "status" },
  },
  {
    field: "function",
    label: "Funktion",
    operators: ["is", "isNot"],
    value: { kind: "function" },
  },
  {
    field: "windowType",
    label: "Fenstertyp",
    operators: ["is", "isNot"],
    value: { kind: "attribute", attribute: "windowType" },
  },
  {
    field: "doorType",
    label: "Türtyp",
    operators: ["is", "isNot"],
    value: { kind: "attribute", attribute: "doorType" },
  },
  {
    field: "typeRef",
    label: "Fenster-/Türtyp",
    operators: ["is", "isNot"],
    value: { kind: "openingType" },
  },
  // The component a Subblock sits in directly, and the topmost Block over all its hosts (#640).
  { field: "host", label: "Host", operators: ["is", "isNot"], value: { kind: "host" } },
  { field: "block", label: "Block", operators: ["is", "isNot"], value: { kind: "block" } },
  // Either form of the ID finds the component: its Main ID and the Branch ID it had before (#461).
  { field: "id", label: "ID", operators: ["is", "isNot", "contains"], value: { kind: "text" } },
  // Which detail of its window or door a promoted detail is (#650).
  { field: "part", label: "Detail", operators: ["is", "isNot"], value: { kind: "part" } },
];

/** The functions of a slab (#305) a criterion on `function` can name, as the kernel lists them. */
const FUNCTIONS: readonly { readonly value: string; readonly label: string }[] = [
  { value: "floor", label: "Boden" },
  { value: "ceiling", label: "Decke" },
  { value: "baseSlab", label: "Bodenplatte" },
  { value: "flatRoof", label: "Flachdach" },
];

const OPERATOR_LABELS: Readonly<Record<CriterionOperator, string>> = {
  is: "ist",
  isNot: "ist nicht",
  lessThan: "kleiner als",
  greaterThan: "größer als",
  contains: "enthält",
};

/** The object types a criterion on `type` can name. */
const TYPES: readonly { readonly value: string; readonly label: string }[] = [
  { value: "wall", label: "Wand" },
  { value: "slab", label: "Decke" },
  { value: "window", label: "Fenster" },
  { value: "door", label: "Tür" },
  { value: "freeform", label: "Freiform" },
  { value: "part", label: "Detail" },
  { value: "stair", label: "Treppe" },
];

/** The Renovation Statuses (#319) a criterion on `renovationStatus` can name, as the kernel lists them. */
const STATUSES: readonly { readonly value: string; readonly label: string }[] = [
  { value: "existing", label: "Bestand" },
  { value: "demolish", label: "Abbruch" },
  { value: "new", label: "Neu" },
];

/** The details (#650) a criterion on `part` can name, as the kernel lists them. */
const DETAILS: readonly { readonly value: string; readonly label: string }[] = [
  { value: "frame", label: "Rahmen" },
  { value: "glazing", label: "Verglasung" },
  { value: "sill-interior", label: "Fensterbank innen" },
  { value: "sill-exterior", label: "Fensterbank außen" },
  { value: "door-frame", label: "Zarge" },
  { value: "leaf", label: "Türblatt" },
];

/** The option for none of a kind of CAD Attribute, value `null` (e.g. direct thickness). */
const NONE = "";

/**
 * One row of the panel: a criterion as it is being edited. `value` is the chosen option (an
 * ID, `NONE` for none, a type, a Storey) or the typed text (a length, a name).
 */
interface CriterionRow {
  readonly key: number;
  readonly field: CriterionField;
  readonly operator: CriterionOperator;
  readonly value: string;
}

/** The criteria the panel starts with: „Typ ist Wand“. */
const START: readonly Criterion[] = [{ field: "type", operator: "is", value: "wall" }];

/** The choices of the rows: the entries of the CAD Attributes and the Storeys. */
interface Choices {
  readonly attributes: readonly CadAttributeList[];
  readonly storeys: ProjectState["storeys"];
  /** The IDs of the walls of every Storey and of what else hosts a component, for `host`. */
  readonly hosts: readonly string[];
  /** The IDs of the Blocks of every Storey, for `block`. */
  readonly blocks: readonly string[];
}

/**
 * The panel *Suchen & Auswählen* (#160), like *Suchen & Auswählen* of Archicad: criteria as
 * rows of field, operator (Vergleich) and value, which all hold together; a row is added
 * with „Kriterium hinzufügen“ and taken out with its „Entfernen“. The values of Layer,
 * Aufbau and Baustoff are chosen from the entries of the project (`cadAttributes`, loaded
 * anew whenever they may have changed, so they follow „Attribute ändern“), with „keiner“ for
 * none; those of Geschoss from its Storeys; Höhe and Dicke are typed in the length unit of
 * the project, Name as a text. Host is chosen from the walls and whatever else hosts a
 * component, Block from the Blocks of the project; Block finds the Block itself and all that
 * sits in it at any depth (#640). Both are a {@link LongSelect} (#626): there can be thousands,
 * and only the visible ones are in the DOM.
 *
 * „Auswählen“, „Hinzufügen“ and „Abziehen“ send the criteria to „nach Kriterien
 * auswählen“ (`selectByCriteria`), which the core evaluates, for the Storey of the view
 * shown (every Storey in 3D), and replace the selection of that view with the hits, add
 * them to it or take them out of it; the panel then shows how many components were hit.
 * With a Markierungsbereich (#162), only the hits that touch it count, in 3D those it shows
 * (see `SelectionTarget.within`).
 * It is a selection, no change and no Undo Step. A value that is no length marks its field
 * and sends nothing; an error of the backend goes to `handleChange`, which shows its
 * message, and the selection stays. While the backend works on it, a second run sends
 * nothing. Without a view shown, the buttons are greyed out.
 *
 * Above the rows, the criteria can be kept as a Kriterien-Set (#161), an entry of
 * `cad/criteria.json`: choosing a set from „Kriterien-Set“ puts its name into „Name des
 * Sets“ and its criteria into the rows; „Neues Set“ keeps the rows. „Set speichern“ saves
 * the rows under the name, into the chosen set or as a new one, which is then chosen; „Set
 * umbenennen“ gives the chosen set the name, „Set löschen“ deletes it. Each is one
 * `changeCadAttributes`, the Undo Step „Attribute ändern“, its answer goes to
 * `handleChange`. Without a name, nothing is saved or renamed; a value that is no length
 * marks its field and saves nothing.
 *
 * It offers the command „Suchen & Auswählen“, which shows the panel (and its side, if
 * hidden) and goes to its first field.
 */
export const FindSelectPanel = memo(function FindSelectPanel({
  targets,
  handleChange,
}: {
  targets: SelectionTargets;
  handleChange: ChangeHandler;
}) {
  const backend = useBackend();
  const units = useUnits();
  const target = useCurrentSelectionTarget(targets);
  const attributes = useCadAttributes();
  const undrawn = useUndrawnBlocks();
  const ofProject = useProject(drawnBlocksOf);
  const choices = useMemo(
    (): Choices => ({ attributes, ...choicesOf(ofProject, undrawn) }),
    [attributes, ofProject, undrawn],
  );
  const nextKey = useRef(0);
  const newKey = () => nextKey.current++;
  const [rows, setRows] = useState<readonly CriterionRow[]>(() =>
    rowsOf(START, units, newKey),
  );
  // Whether a run found invalid values: from then on, every invalid one is marked.
  const [tried, setTried] = useState(false);
  const [hits, setHits] = useState<number | null>(null);
  const running = useRef(false);
  const sets = attributes.find((list) => list.kind === "criteriaSet")?.entries ?? [];
  const [chosenId, setChosenId] = useState<string | null>(null);
  // A set that is gone, e.g. after Rückgängig, is no longer chosen.
  const chosen = sets.find((set) => set.id === chosenId) ?? null;
  const [name, setName] = useState("");
  const named = name.trim();
  const saving = useRef(false);

  const change = (key: number, update: (row: CriterionRow) => CriterionRow) =>
    setRows((current) => current.map((row) => (row.key === key ? update(row) : row)));

  function choose(id: string): void {
    const set = sets.find((candidate) => candidate.id === id) ?? null;
    setChosenId(set?.id ?? null);
    setName(set?.name ?? "");
    if (set !== null) {
      setRows(rowsOf(criteriaOf(set), units, newKey));
      setTried(false);
      setHits(null);
    }
  }

  /** Sends `edit` as „Attribute ändern“; accepted, `then` gets the IDs it created. */
  async function sendEdit(
    edit: CadAttributeEdit,
    then: (created: string[]) => void,
  ): Promise<void> {
    if (saving.current) {
      return;
    }
    saving.current = true;
    try {
      const result = await backend.changeCadAttributes([edit]);
      if (handleChange(result) === "accepted") {
        then(createdIds(result));
      }
    } finally {
      saving.current = false;
    }
  }

  function save(): void {
    const criteria = rows.map((row) => criterionOf(row, units));
    if (named === "") {
      return;
    }
    if (criteria.some((criterion) => criterion === null)) {
      setTried(true);
      return;
    }
    const settings: ParameterSetting[] = [
      { key: "name", value: named },
      { key: "criteria", value: criteriaRows(criteria as Criterion[]) },
    ];
    void sendEdit(
      chosen === null
        ? { action: "create", kind: "criteriaSet", settings }
        : { action: "change", id: chosen.id, settings },
      (created) => {
        if (created.length > 0) {
          setChosenId(created[0]);
        }
      },
    );
  }

  async function run(how: SelectionUpdate): Promise<void> {
    if (target === null || running.current) {
      return;
    }
    const criteria = rows.map((row) => criterionOf(row, units));
    if (criteria.some((criterion) => criterion === null)) {
      setTried(true);
      return;
    }
    running.current = true;
    try {
      const found = await backend.selectByCriteria(
        criteria as Criterion[],
        target.storeyId,
        target.savedViewId,
      );
      if (found.status === "error") {
        handleChange(found);
        return;
      }
      // In a floor plan with a Markierungsbereich, only the hits that touch it.
      const kept = target.within(found.data);
      target.select(kept, how);
      setHits(kept.length);
    } finally {
      running.current = false;
    }
  }

  return (
    <div className="find-select">
      <div className="find-select-set">
        <select
          className="field-input"
          aria-label="Kriterien-Set"
          value={chosen?.id ?? ""}
          onChange={(event) => choose(event.target.value)}
        >
          <option value="">Neues Set</option>
          {sets.map((set) => (
            <option key={set.id} value={set.id}>
              {set.name}
            </option>
          ))}
        </select>
        <input
          className="field-input"
          aria-label="Name des Sets"
          placeholder="Name des Sets"
          value={name}
          onChange={(event) => setName(event.target.value)}
        />
        <div className="find-select-buttons">
          <button type="button" className="btn" disabled={named === ""} onClick={save}>
            Set speichern
          </button>
          <button
            type="button"
            className="btn"
            disabled={chosen === null || named === ""}
            onClick={() =>
              chosen !== null &&
              void sendEdit(
                { action: "change", id: chosen.id, settings: [{ key: "name", value: named }] },
                () => {},
              )
            }
          >
            Set umbenennen
          </button>
          <button
            type="button"
            className="btn"
            disabled={chosen === null}
            onClick={() =>
              chosen !== null &&
              void sendEdit({ action: "delete", id: chosen.id }, () => {
                setChosenId(null);
                setName("");
              })
            }
          >
            Set löschen
          </button>
        </div>
      </div>
      <ol className="find-select-rows" aria-label="Kriterien">
        {rows.map((row) => (
          <li key={row.key} className="find-select-row">
            <CriterionEditor
              row={row}
              choices={choices}
              units={units}
              marked={(tried || row.value !== "") && criterionOf(row, units) === null}
              onChange={(update) => change(row.key, update)}
            />
            <button
              type="button"
              className="btn"
              aria-label="Kriterium entfernen"
              title="Kriterium entfernen"
              onClick={() => setRows((current) => current.filter((other) => other.key !== row.key))}
            >
              ×
            </button>
          </li>
        ))}
      </ol>
      <button
        type="button"
        className="btn"
        onClick={() =>
          setRows((current) => [...current, newRow("type", newKey(), choices, target)])
        }
      >
        Kriterium hinzufügen
      </button>
      <div className="find-select-buttons">
        {(
          [
            ["replace", "Auswählen"],
            ["add", "Hinzufügen"],
            ["remove", "Abziehen"],
          ] as const
        ).map(([how, label]) => (
          <button
            key={how}
            type="button"
            className={how === "replace" ? "btn primary" : "btn"}
            disabled={target === null}
            onClick={() => void run(how)}
          >
            {label}
          </button>
        ))}
      </div>
      <p className="find-select-hits" role="status">
        {hits === null ? "" : `${hits} Treffer`}
      </p>
    </div>
  );
});

/** The IDs of what `of` takes of the floor plans of `project` and its open Saved Views, each once. */
const drawnIn = (
  project: ProjectState,
  of: (scene: StoreyScene) => readonly { readonly entityId: string }[],
): string[] => [
  ...new Set(
    [...project.scenes, ...(project.viewScenes ?? []).map(({ scene }) => scene)].flatMap((scene) =>
      of(scene).map(({ entityId }) => entityId),
    ),
  ),
];

/** What the {@link Choices} take of the state of the project. */
const drawnBlocksOf = (project: ProjectState) => ({
  storeys: project.storeys,
  // Also those only an open Saved View shows, on a Layer hidden in the project (#599).
  walls: drawnIn(project, (scene) => scene.walls),
  slabs: drawnIn(project, (scene) => scene.slabs ?? []),
});

/** The hosts and blocks no scene names as such, e.g. a Freiform, by ID. */
interface UndrawnBlocks {
  readonly hosts: readonly string[];
  readonly blocks: readonly string[];
}

/** Without a component a scene does not draw. */
const NONE_UNDRAWN: UndrawnBlocks = { hosts: [], blocks: [] };

/**
 * The {@link UndrawnBlocks} of the open project, which only its Bauteil-Liste names; the same ones
 * until they change, so that the list of a wall changed renders the panel no second time (#628).
 */
function useUndrawnBlocks(): UndrawnBlocks {
  const store = useProjectStore();
  const loadComponents = useComponentListLoader();
  const [undrawn, setUndrawn] = useKeptState(NONE_UNDRAWN);
  useAnswerEffect(
    ["components"],
    () => {
      let current = true;
      void loadComponents().then((loaded) => {
        if (!current) {
          return;
        }
        const components = loaded.status === "ok" ? loaded.data : [];
        const { walls, slabs } = drawnBlocksOf(store.project);
        const drawn = new Set([...walls, ...slabs]);
        const hosts = new Set(components.flatMap(({ hostId }) => hostId ?? []));
        setUndrawn({
          // A slab too, which is a host only with something in it.
          hosts: [...hosts].filter((id) => !walls.includes(id)),
          blocks: components
            .filter(({ id, hostId }) => hostId == null && !drawn.has(id))
            .map(({ id }) => id),
        });
      });
      return () => {
        current = false;
      };
    },
    [store, loadComponents, setUndrawn],
  );
  return undrawn;
}

/** The {@link Choices} of the drawn blocks and of those no scene draws. */
function choicesOf(
  { storeys, walls, slabs }: ReturnType<typeof drawnBlocksOf>,
  undrawn: UndrawnBlocks,
): Omit<Choices, "attributes"> {
  return {
    storeys,
    hosts: [...walls, ...undrawn.hosts],
    blocks: [...walls, ...slabs, ...undrawn.blocks],
  };
}

/** The field, operator and value of one row. */
function CriterionEditor({
  row,
  choices,
  units,
  marked,
  onChange,
}: {
  row: CriterionRow;
  choices: Choices;
  units: ProjectUnits;
  marked: boolean;
  onChange: (update: (row: CriterionRow) => CriterionRow) => void;
}) {
  const field = fieldOf(row.field);
  const value = field.value;
  // With a wall per option there can be thousands.
  const options = useMemo(() => optionsOf(value, choices), [value, choices]);
  return (
    <>
      <select
        className="field-input"
        aria-label="Feld"
        value={row.field}
        onChange={(event) => {
          const chosen = event.target.value as CriterionField;
          onChange((current) => newRow(chosen, current.key, choices, null));
        }}
      >
        {FIELDS.map(({ field: name, label }) => (
          <option key={name} value={name}>
            {label}
          </option>
        ))}
      </select>
      <select
        className="field-input"
        aria-label="Vergleich"
        value={row.operator}
        onChange={(event) => {
          const operator = event.target.value as CriterionOperator;
          onChange((current) => ({ ...current, operator }));
        }}
      >
        {field.operators.map((operator) => (
          <option key={operator} value={operator}>
            {OPERATOR_LABELS[operator]}
          </option>
        ))}
      </select>
      {value.kind === "length" || value.kind === "text" ? (
        <span className="find-select-value">
          <input
            className="field-input"
            aria-label="Wert"
            aria-invalid={marked}
            value={row.value}
            onChange={(event) => {
              const text = event.target.value;
              onChange((current) => ({ ...current, value: text }));
            }}
          />
          {value.kind === "length" ? <span>{lengthSymbol(units)}</span> : null}
        </span>
      ) : value.kind === "host" || value.kind === "block" ? (
        <LongSelect
          className="field-input"
          label="Wert"
          value={row.value}
          options={options}
          onChoose={(chosen) => onChange((current) => ({ ...current, value: chosen }))}
        />
      ) : (
        <select
          className="field-input"
          aria-label="Wert"
          value={row.value}
          onChange={(event) => {
            const chosen = event.target.value;
            onChange((current) => ({ ...current, value: chosen }));
          }}
        >
          {options.map((option) => (
            <option key={option.value} value={option.value}>
              {option.label}
            </option>
          ))}
        </select>
      )}
    </>
  );
}

/** The label of an entry as a value: its name; a Window or Door Type with its code, „F01 Holz-Metall“. */
function attributeLabel(entry: CadAttributeEntry): string {
  const code = entry.values.find(({ key }) => key === "code")?.value;
  return typeof code === "string" && code !== "" ? `${code} ${entry.name}` : entry.name;
}

function fieldOf(field: CriterionField): (typeof FIELDS)[number] {
  return FIELDS.find((entry) => entry.field === field) ?? FIELDS[0];
}

/** What can be chosen as the value of a field that offers a list. */
function optionsOf(
  value: ValueKind,
  choices: Choices,
): readonly { readonly value: string; readonly label: string }[] {
  switch (value.kind) {
    case "type":
      return TYPES;
    case "function":
      return FUNCTIONS;
    case "status":
      return STATUSES;
    case "storey":
      return choices.storeys.map((storey) => ({ value: storey.id, label: storey.name }));
    case "attribute":
      return [
        ...(choices.attributes.find((list) => list.kind === value.attribute)?.entries ?? []).map(
          (entry) => ({ value: entry.id, label: attributeLabel(entry) }),
        ),
        { value: NONE, label: "keiner" },
      ];
    case "openingType":
      return [
        ...(["windowType", "doorType"] as const).flatMap((kind) =>
          (choices.attributes.find((list) => list.kind === kind)?.entries ?? []).map((entry) => ({
            value: entry.id,
            label: attributeLabel(entry),
          })),
        ),
        { value: NONE, label: "keiner" },
      ];
    case "host":
      return choices.hosts.map((id) => ({ value: id, label: id }));
    case "block":
      return choices.blocks.map((id) => ({ value: id, label: id }));
    case "part":
      return DETAILS;
    default:
      return [];
  }
}

/**
 * A new row on `field` with `is` and its first value: the type „Wand“, the first entry (or
 * none), the Storey of the view `target` (or the first), an empty text.
 */
function newRow(
  field: CriterionField,
  key: number,
  choices: Choices,
  target: { readonly storeyId: string | null } | null,
): CriterionRow {
  const value = fieldOf(field).value;
  const first =
    value.kind === "storey" && target?.storeyId != null
      ? target.storeyId
      : (optionsOf(value, choices)[0]?.value ?? "");
  return { key, field, operator: "is", value: first };
}

/**
 * `criteria` as rows, e.g. those the panel starts with; a length in the units of the
 * project, `null` as none.
 */
function rowsOf(
  criteria: readonly Criterion[],
  units: ProjectUnits,
  newKey: () => number,
): CriterionRow[] {
  return criteria.map((criterion) => {
    const field = fieldOf(criterion.field as CriterionField);
    const value =
      criterion.value === null
        ? NONE
        : field.value.kind === "length" && typeof criterion.value === "number"
          ? lengthText(criterion.value, units)
          : String(criterion.value);
    return {
      key: newKey(),
      field: field.field,
      operator: criterion.operator as CriterionOperator,
      value,
    };
  });
}

/** The criterion of `row`; `null` if its value is invalid (a length that is no number). */
function criterionOf(row: CriterionRow, units: ProjectUnits): Criterion | null {
  const value = fieldOf(row.field).value;
  switch (value.kind) {
    case "length": {
      const metres = parseLength(row.value, units);
      return metres === null ? null : { field: row.field, operator: row.operator, value: metres };
    }
    case "attribute":
    case "openingType":
      return {
        field: row.field,
        operator: row.operator,
        value: row.value === NONE ? null : row.value,
      };
    default:
      return { field: row.field, operator: row.operator, value: row.value };
  }
}

/**
 * The criteria of the Kriterien-Set `set`, from the rows of its parameter `criteria` (a row
 * of field, operator and value per criterion, see `criteriaRows`).
 */
function criteriaOf(set: CadAttributeEntry): Criterion[] {
  const rows = valueOf(set.values, "criteria")?.value;
  if (!Array.isArray(rows)) {
    return [];
  }
  return rows.map((row) => {
    const cell = (key: string) => valueOf(row, key)?.value ?? null;
    const value = cell("value");
    return {
      field: String(cell("field")),
      operator: String(cell("operator")),
      value: typeof value === "number" || typeof value === "string" ? value : null,
    };
  });
}

/**
 * `criteria` as the value of the parameter `criteria` of a Kriterien-Set; the panel makes
 * values of numbers, texts and `null` only, so another kind of JSON value stays empty.
 */
function criteriaRows(criteria: readonly Criterion[]): ParameterSetting[][] {
  return criteria.map(({ field, operator, value }) => [
    { key: "field", value: field },
    { key: "operator", value: operator },
    { key: "value", value: typeof value === "number" || typeof value === "string" ? value : null },
  ]);
}

/**
 * The CAD Attributes of the open project (`cadAttributes`), loaded anew whenever they may have
 * changed; none until loaded or if the backend cannot give them. The panels „Ebenen“ (#174) and
 * „Oberflächen-Katalog“ read theirs through it as well, and the core is asked once for all.
 */
export function useCadAttributes(): readonly CadAttributeList[] {
  return useCadAttributeLists(true) ?? NO_ATTRIBUTES;
}

const NO_ATTRIBUTES: readonly CadAttributeList[] = [];
