import { useEffect, useState, type FormEvent } from "react";

import type {
  CadAttributeEdit,
  CadAttributeKind,
  CadAttributeList,
  ObjectParameter,
  ParameterDefinition,
  ParameterSetting,
  ProjectState,
  ProjectUnits,
} from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import { useAction, useDialogFor, useLayoutContract, useOpenDialog } from "../layout/contract";
import { roundCoordinate } from "../plan/WallPlan";
import { changeHandler } from "./Changes";
import { DeleteConfirm } from "./DeleteConfirm";
import {
  MaterialPriorityView,
  MaterialViewSwitch,
  type PriorityMaterial,
} from "./MaterialPriorityView";
import { NewEntryButton } from "./NewEntryButton";
import { changedSettings, fieldValue, initialForm, type ParameterForm } from "./ParameterForm";
import { ParameterList } from "./ParameterList";
import { RenovationFilterPreview } from "./RenovationFilterPreview";
import { SURFACE_CATALOG_PANEL } from "./SurfaceCatalogPanel";
import { HeldUnits, lengthSymbol, lengthText, useUnits } from "./Units";
import "./AttributeEditor.css";
import "./AttributeList.css";

/**
 * The kinds of CAD Attribute that have an editor, each with its entry in the menu
 * „Attribute“, the id of its dialog with the layout contract and of its action, and the
 * title of the dialog.
 */
export const ATTRIBUTE_EDITORS: readonly {
  readonly kind: CadAttributeKind;
  readonly id: string;
  readonly label: string;
  readonly title: string;
}[] = [
  {
    kind: "layer",
    id: "attributes-layer",
    label: "Layer",
    title: "Layer anlegen, umbenennen, ein- und ausblenden",
  },
  {
    kind: "penSet",
    id: "attributes-pen-set",
    label: "Stifte",
    title: "Stifte mit Nummer, Farbe und Dicke bearbeiten",
  },
  {
    kind: "hatchPattern",
    id: "attributes-hatch-pattern",
    label: "Schraffur-Muster",
    title: "Schraffur-Muster als Vollfläche oder aus Linienscharen bearbeiten",
  },
  {
    kind: "buildingMaterial",
    id: "attributes-building-material",
    label: "Baustoffe",
    title: "Baustoffe mit Schnittschraffur, Stiften, Oberfläche und Priorität bearbeiten",
  },
  {
    kind: "surface",
    id: "attributes-surface",
    label: "Oberflächen",
    title: "Oberflächen mit Farbe, Textur, Rauheit, Metall und Transparenz bearbeiten",
  },
  {
    kind: "assembly",
    id: "attributes-assembly",
    label: "Aufbauten",
    title: "Aufbauten aus Schichten zusammenstellen",
  },
  {
    kind: "lineType",
    id: "attributes-line-type",
    label: "Linientypen",
    title: "Linientypen durchgezogen oder gestrichelt aus Strichen und Lücken bearbeiten",
  },
  {
    kind: "layerCombination",
    id: "attributes-layer-combination",
    label: "Layer-Kombinationen",
    title: "Layer-Kombinationen umbenennen, duplizieren, löschen und als Tabelle bearbeiten",
  },
  // The types of windows and doors (#344), with the values of a window or door.
  {
    kind: "windowType",
    id: "attributes-window-type",
    label: "Fenstertypen",
    title: "Fenstertypen mit Kürzel, Rahmen, Teilung, Verglasung, Fensterbank und Laibung bearbeiten",
  },
  {
    kind: "doorType",
    id: "attributes-door-type",
    label: "Türtypen",
    title: "Türtypen mit Kürzel, Türblatt, Zarge und Laibung bearbeiten",
  },
  {
    kind: "renovationFilter",
    id: "attributes-renovation-filter",
    label: "Umbau-Filter",
    title: "Umbau-Filter anlegen und festlegen, welchen Umbau-Status sie zeigen",
  },
  {
    kind: "modelViewOptions",
    id: "attributes-model-view-options",
    label: "Modellansichtsoptionen",
    title: "Modellansichtsoptionen mit Schraffuren, Aufbauten, Fenstern und Türen bearbeiten",
  },
  {
    kind: "overrideRule",
    id: "attributes-override-rule",
    label: "Override-Regeln",
    title: "Override-Regeln anlegen: ein Kriterien-Set und wie der Grundriss zeichnet, was es trifft",
  },
];

/**
 * Offers an entry of the menu „Attribute“ per kind of {@link ATTRIBUTE_EDITORS} while the
 * calling component is mounted, and registers the editor of each kind as its id, which hands
 * the new project state to `onChanged`: the entry opens it on the first entry, and
 * {@link useAttributeEditorOpener} on a chosen one.
 */
export function useAttributeActions(onChanged: (state: ProjectState) => void): void {
  for (const editor of ATTRIBUTE_EDITORS) {
    // ATTRIBUTE_EDITORS is constant, so the hooks are always called in the same order.
    const open = useDialogFor<string | null>({
      id: editor.id,
      title: editor.label,
      component: (start) => (
        <HeldUnits>
          <AttributeEditor
            kind={editor.kind}
            dialogId={editor.id}
            onChanged={onChanged}
            start={start ?? null}
          />
        </HeldUnits>
      ),
    });
    useAction({
      id: editor.id,
      changesProject: true,
      label: editor.label,
      menu: "attributes",
      title: editor.title,
      run: () => open(null),
    });
  }
}

/**
 * Opens the editor of `kind`, which {@link useAttributeActions} registers, on the entry
 * `start`, e.g. the Layer of a double click in the panel „Ebenen“ (#174).
 */
export function useAttributeEditorOpener(kind: CadAttributeKind): (start: string) => void {
  return useOpenDialog<string | null>(editorId(kind));
}

/** The id of the editor of `kind` with the layout contract. */
function editorId(kind: CadAttributeKind): string {
  const editor = ATTRIBUTE_EDITORS.find((candidate) => candidate.kind === kind);
  if (editor === undefined) {
    throw new Error(`no attribute editor for ${kind}`);
  }
  return editor.id;
}

/**
 * One entry as the editor holds it until OK: an entry of the project (`id`) or a new one
 * (`id` `null`), the values it had when the editor opened and what its fields hold now.
 */
interface Draft {
  /** Tells the drafts apart, new ones included. */
  readonly key: string;
  readonly id: string | null;
  readonly values: readonly ObjectParameter[];
  readonly form: ParameterForm;
  readonly usages: number;
}

/**
 * The building block „Attribut-Editor“, the same for every kind of CAD Attribute (see
 * {@link ATTRIBUTE_EDITORS}): on the left the list of the entries of `kind` with a search
 * field, „Neu“, „Duplizieren“ and „Löschen“, on the right the building block
 * „Parameterliste“ for the chosen entry, below OK and „Abbrechen“. Each entry shows how many
 * components and other entries use it; while that is more than none, „Löschen“ is greyed
 * out, as it is for the last Pen Set. For a kind with supplied entries (Pen Sets, #184),
 * „Neu“ starts from the one chosen in its menu (see {@link NewEntryButton}). The editor of
 * the Surfaces has „Katalog“ instead, which closes it and shows the panel
 * „Oberflächen-Katalog“ (#189); with unsaved changes it asks first: „Übernehmen“ (like OK,
 * then the panel), „Verwerfen“ or „Abbrechen“ (stay, #211).
 *
 * Everything stays in the editor until OK, which sends every new, changed and deleted entry
 * as one `changeCadAttributes`, the Undo Step „Attribute ändern“; without a change it only
 * closes. Accepted, the editor closes and the new project state goes to `onChanged`;
 * blocked or an error, it stays open and shows the core's message. While a field holds no
 * valid value, OK is greyed out. „Abbrechen“ and Escape throw everything away. It is
 * mounted only while it is open, so it loads anew every time.
 *
 * The editor of the Building Materials switches the right side between „Liste“ (the
 * parameter list) and „Nach Priorität“ (#183, see {@link MaterialPriorityView}), where
 * dragging a material sets the field „Verschneidungspriorität“ of the drafts it changes.
 *
 * It opens on the entry `start` if given (a double click in the panel „Ebenen“, #174),
 * otherwise on the first.
 */
export function AttributeEditor({
  kind,
  dialogId,
  onChanged,
  start = null,
}: {
  kind: CadAttributeKind;
  dialogId: string;
  onChanged: (state: ProjectState) => void;
  start?: string | null;
}) {
  const backend = useBackend();
  const contract = useLayoutContract();
  const units = useUnits();
  const [list, setList] = useState<CadAttributeList | null>(null);
  const [drafts, setDrafts] = useState<readonly Draft[]>([]);
  const [deleted, setDeleted] = useState<readonly string[]>([]);
  const [selected, setSelected] = useState<string | null>(null);
  const [search, setSearch] = useState("");
  const [newCount, setNewCount] = useState(0);
  // Why the core did not change the attributes, until the next try.
  const [refusal, setRefusal] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  // „Katalog“ asks what to do with unsaved changes (#211).
  const [asking, setAsking] = useState(false);
  // The view „Nach Priorität“ of the Building Materials (#183) instead of the parameter list.
  const [byPriority, setByPriority] = useState(false);
  // The entry whose deletion the editor asks about: a used Window or Door Type (#346).
  const [asked, setAsked] = useState<string | null>(null);
  const close = () => contract.closeDialog(dialogId);
  // The entry to choose first, as the editor opened.
  const [startId] = useState(start);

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
      if (loaded !== null) {
        setDrafts(
          loaded.entries.map((entry) => ({
            key: entry.id,
            id: entry.id,
            values: entry.values,
            form: initialForm(loaded.parameters, entry.values, units),
            usages: entry.usages,
          })),
        );
        const first = loaded.entries.find((entry) => entry.id === startId) ?? loaded.entries[0];
        setSelected(first?.id ?? null);
      }
    });
    return () => {
      current = false;
    };
  }, [backend, kind, units, startId]);

  const parameters = list?.parameters ?? [];
  const edits = list === null ? null : editsOf(kind, list, drafts, deleted, units);
  const chosen = drafts.find((draft) => draft.key === selected) ?? null;
  const needle = search.trim().toLowerCase();
  const shown = drafts.filter((draft) => nameOf(draft).toLowerCase().includes(needle));
  const keptBecause = chosen === null ? null : whyKept(kind, chosen, drafts);

  /** Adds a new entry with `form` after the others and chooses it. */
  function add(form: ParameterForm) {
    const key = `new-${newCount + 1}`;
    setNewCount((count) => count + 1);
    setDrafts((current) => [...current, { key, id: null, values: [], form, usages: 0 }]);
    setSelected(key);
  }

  function remove(draft: Draft) {
    if (whyKept(kind, draft, drafts) !== null) {
      return;
    }
    if (draft.id !== null) {
      setDeleted((current) => [...current, draft.id as string]);
    }
    const index = drafts.indexOf(draft);
    const rest = drafts.filter((other) => other !== draft);
    setDrafts(rest);
    setSelected(rest[Math.min(index, rest.length - 1)]?.key ?? null);
  }

  /** Sends the changes like OK; `after` runs once the editor has closed. */
  async function accept(after?: () => void) {
    if (busy || edits === null) {
      return;
    }
    if (edits.length === 0) {
      close();
      after?.();
      return;
    }
    setBusy(true);
    setRefusal(null);
    try {
      // The core's message stays in the editor, not in a toast.
      const handleChange = changeHandler(onChanged, setRefusal);
      if (handleChange(await backend.changeCadAttributes(edits)) === "accepted") {
        close();
        after?.();
      }
    } finally {
      setBusy(false);
    }
  }

  function confirm(event: FormEvent) {
    event.preventDefault();
    void accept();
  }

  const showCatalogue = () => contract.showPanel(SURFACE_CATALOG_PANEL);

  return (
    <form className="dialog-form attribute-form" onSubmit={confirm}>
      <div className="attribute-editor">
        <div className="attribute-entries">
          <input
            className="field-input"
            type="search"
            aria-label="Suchen"
            placeholder="Suchen"
            value={search}
            onChange={(event) => setSearch(event.target.value)}
          />
          <ul className="attribute-list" role="listbox" aria-label="Einträge">
            {shown.map((draft) => (
              <li
                key={draft.key}
                role="option"
                aria-selected={draft.key === selected}
                className="attribute-item"
                onClick={() => setSelected(draft.key)}
              >
                <span className="attribute-name">{nameOf(draft)}</span>
                {draft.usages > 0 ? (
                  <span
                    className="attribute-usages"
                    title={`Verwendet von ${draft.usages} Bauteilen, Attributen oder Saved Views`}
                  >
                    {draft.usages}
                  </span>
                ) : null}
              </li>
            ))}
          </ul>
          <div className="attribute-buttons">
            <NewEntryButton
              list={list}
              onNew={(values) => add(initialForm(parameters, values, units))}
              // The supplied Surfaces are the Oberflächen-Katalog, behind „Katalog“ (#189).
              offersSupplied={kind !== "surface"}
            />
            <button
              type="button"
              className="btn"
              disabled={chosen === null}
              onClick={() => {
                if (chosen !== null) {
                  add({ ...chosen.form, name: `${nameOf(chosen)} Kopie` });
                }
              }}
            >
              Duplizieren
            </button>
            <button
              type="button"
              className="btn"
              disabled={chosen === null || keptBecause !== null}
              title={keptBecause ?? undefined}
              onClick={() => {
                if (chosen === null) {
                  return;
                }
                // A used type goes after a question: its windows keep its values (#346).
                if (isOpeningType(kind) && chosen.usages > 0) {
                  setAsked(chosen.key);
                } else {
                  remove(chosen);
                }
              }}
            >
              Löschen
            </button>
            {kind !== "surface" ? null : (
              <button
                type="button"
                className="btn"
                title="Oberflächen-Katalog: mitgelieferte Oberflächen übernehmen"
                onClick={() => {
                  // Unsaved changes (or a field without a valid value) are asked about first.
                  if (edits === null || edits.length > 0) {
                    setAsking(true);
                    return;
                  }
                  close();
                  showCatalogue();
                }}
              >
                Katalog
              </button>
            )}
          </div>
          {chosen === null || asked !== chosen.key ? null : (
            <DeleteConfirm
              question={typeQuestion(kind, chosen)}
              onClose={() => setAsked(null)}
              onDelete={() => remove(chosen)}
            />
          )}
        </div>
        <div className="attribute-settings">
          {kind !== "buildingMaterial" ? null : (
            <MaterialViewSwitch byPriority={byPriority} onChange={setByPriority} />
          )}
          {!byPriority ? null : (
            <MaterialPriorityView
              materials={priorityMaterials(parameters, drafts, units)}
              chosen={selected}
              onChoose={setSelected}
              onPriorities={(priorities) =>
                setDrafts((current) =>
                  current.map((draft) => {
                    const priority = priorities.get(draft.key);
                    return priority === undefined
                      ? draft
                      : { ...draft, form: { ...draft.form, priority: String(priority) } };
                  }),
                )
              }
            />
          )}
          {chosen === null || byPriority ? null : (
            <ParameterList
              parameters={parameters}
              values={chosen.values}
              form={chosen.form}
              onEdit={(key, text) =>
                setDrafts((current) =>
                  current.map((draft) =>
                    draft === chosen ? { ...draft, form: { ...draft.form, [key]: text } } : draft,
                  ),
                )
              }
            />
          )}
          {chosen === null || kind !== "renovationFilter" ? null : (
            <RenovationFilterPreview parameters={parameters} form={chosen.form} />
          )}
          {chosen === null || kind !== "assembly" ? null : (
            <p className="attribute-total">{totalThickness(parameters, chosen.form, units)}</p>
          )}
        </div>
      </div>
      {!asking ? null : (
        <div className="dialog-ask" role="alertdialog" aria-label="Ungespeicherte Änderungen">
          <p>Der Editor hat ungespeicherte Änderungen.</p>
          <div className="dialog-buttons">
            <button
              type="button"
              className="btn primary"
              disabled={busy || edits === null}
              onClick={() => {
                setAsking(false);
                void accept(showCatalogue);
              }}
            >
              Übernehmen
            </button>
            <button
              type="button"
              className="btn"
              onClick={() => {
                close();
                showCatalogue();
              }}
            >
              Verwerfen
            </button>
            <button type="button" className="btn" onClick={() => setAsking(false)}>
              Abbrechen
            </button>
          </div>
        </div>
      )}
      {refusal === null ? null : (
        <p className="dialog-refusal" role="alert">
          {refusal}
        </p>
      )}
      <div className="dialog-buttons">
        <button type="submit" className="btn primary" disabled={busy || edits === null}>
          OK
        </button>
        <button type="button" className="btn" onClick={close}>
          Abbrechen
        </button>
      </div>
    </form>
  );
}

/**
 * „Gesamtdicke: …“ of the Assembly whose fields hold `form`: the sum of the thicknesses of
 * its layers, in the length unit of `units`; „–“ while a layer holds no valid value.
 */
function totalThickness(
  parameters: readonly ParameterDefinition[],
  form: ParameterForm,
  units: ProjectUnits,
): string {
  const layers = parameters.find((parameter) => parameter.key === "layers");
  const rows = layers === undefined ? undefined : fieldValue(layers, form, units);
  if (!Array.isArray(rows)) {
    return "Gesamtdicke: –";
  }
  const sum = rows.reduce((total, row) => {
    const thickness = row.find((cell) => cell.key === "thickness")?.value;
    return total + (typeof thickness === "number" ? thickness : 0);
  }, 0);
  // Rounded to a nanometre, so that 0.015 + 0.3 + 0.05 shows as 0.365 does.
  const rounded = roundCoordinate(sum);
  return `Gesamtdicke: ${lengthText(rounded, units)} ${lengthSymbol(units)}`;
}

/**
 * Why `draft` cannot be deleted, as the tooltip of the greyed out „Löschen“: a component,
 * an entry or a Saved View uses it, or it is the last Pen Set of the project (#184); `null` if it can.
 */
function whyKept(kind: CadAttributeKind, draft: Draft, drafts: readonly Draft[]): string | null {
  // A used Window or Door Type can go: its windows and doors keep its values (#346).
  if (draft.usages > 0 && !isOpeningType(kind)) {
    return `Wird von ${draft.usages} Bauteilen, Attributen oder Saved Views verwendet`;
  }
  if (kind === "penSet" && drafts.length === 1) {
    return "Ein Projekt braucht mindestens ein Stiftset";
  }
  return null;
}

/** Whether `kind` is the Window or Door Types. */
function isOpeningType(kind: CadAttributeKind): boolean {
  return kind === "windowType" || kind === "doorType";
}

/** The question before a used Window or Door Type is deleted. */
function typeQuestion(kind: CadAttributeKind, draft: Draft): string {
  const users =
    kind === "doorType"
      ? draft.usages === 1
        ? "1 Tür"
        : `${draft.usages} Türen`
      : draft.usages === 1
        ? "1 Fenster"
        : `${draft.usages} Fenstern`;
  return `„${nameOf(draft)}“ wird von ${users} verwendet. ${
    kind === "doorType" ? "Die Türen behalten" : "Die Fenster behalten"
  } seine Werte in ihrer eigenen Datei und verlieren den Typ.`;
}

/**
 * The name a draft shows in the list: what its field „Name“ holds, after the code of a Window
 * or Door Type (#344), e.g. „F01 Holz-Metall“.
 */
function nameOf(draft: Draft): string {
  const name = draft.form.name ?? "";
  return draft.form.code === undefined || draft.form.code === "" ? name : `${draft.form.code} ${name}`;
}

/** The Building Materials of `drafts` with what their field „Verschneidungspriorität“ holds. */
function priorityMaterials(
  parameters: readonly ParameterDefinition[],
  drafts: readonly Draft[],
  units: ProjectUnits,
): PriorityMaterial[] {
  const priority = parameters.find((parameter) => parameter.key === "priority");
  return drafts.map((draft) => {
    const value = priority === undefined ? undefined : fieldValue(priority, draft.form, units);
    return {
      key: draft.key,
      name: nameOf(draft),
      priority: typeof value === "number" ? value : null,
    };
  });
}

/**
 * The settings `settings` of the new entry `draft` without its code (Kürzel, #344) while it is
 * the code a new entry starts with or that of another entry, e.g. of a duplicated one: the core
 * then gives it the next free one, also to several new entries of one change.
 */
function withoutTakenCode(
  list: CadAttributeList,
  drafts: readonly Draft[],
  draft: Draft,
  settings: ParameterSetting[],
): ParameterSetting[] {
  const code = settings.find(({ key }) => key === "code")?.value;
  if (code === undefined) {
    return settings;
  }
  const initial = list.newValues.find(({ key }) => key === "code")?.value;
  const taken =
    code === initial || drafts.some((other) => other !== draft && other.form.code === code);
  return taken ? settings.filter(({ key }) => key !== "code") : settings;
}

/**
 * What OK sends: a change per entry of the project with a changed field, in the order of
 * the list, then each new entry with all its fields, then each deleted entry; `null` while a
 * field of any entry holds no valid value.
 */
function editsOf(
  kind: CadAttributeKind,
  list: CadAttributeList,
  drafts: readonly Draft[],
  deleted: readonly string[],
  units: ProjectUnits,
): CadAttributeEdit[] | null {
  const changes: CadAttributeEdit[] = [];
  const creates: CadAttributeEdit[] = [];
  for (const draft of drafts) {
    const settings = changedSettings(list.parameters, draft.values, draft.form, units);
    if (settings === null) {
      return null;
    }
    if (draft.id === null) {
      creates.push({ action: "create", kind, settings: withoutTakenCode(list, drafts, draft, settings) });
    } else if (settings.length > 0) {
      changes.push({ action: "change", id: draft.id, settings });
    }
  }
  return [...changes, ...creates, ...deleted.map((id): CadAttributeEdit => ({ action: "delete", id }))];
}
