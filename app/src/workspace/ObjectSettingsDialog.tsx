import { useEffect, useMemo, useState, type FormEvent } from "react";

import type {
  BackendClient,
  ErrorMessage,
  ObjectParameter,
  ParameterDefinition,
  ProjectState,
  Protrusion,
  Result,
} from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import { useDialogFor, useLayoutContract } from "../layout/contract";
import { changeHandler } from "./Changes";
import { useComponentListLoader } from "./ComponentListSource";
import { changedSettings, editedForm, initialForm, type ParameterForm } from "./ParameterForm";
import { ParameterList } from "./ParameterList";
import { PartHostNote } from "./PartHostNote";
import { PART, partFields, partHost, type PartHost } from "./PartSettings";
import { ProtrusionNote } from "./ProtrusionNote";
import {
  changedAngles,
  edgeRows,
  initialEdgeTexts,
  SlabEdgeAngles,
  type EdgeRow,
  type EdgeTexts,
} from "./SlabEdgeAngles";
import {
  OBJECT_SETTINGS_DIALOG,
  TOOL_PRESETS_DIALOG,
  type SettingsTarget,
} from "./SettingsDialogs";
import {
  branchSource,
  projectSource,
  type SettingsBranch,
  type SettingsSource,
} from "./SettingsSource";
import { toolOfKind } from "./ToolRegistry";
import { HeldUnits, useUnits } from "./Units";
import "./ObjectSettingsDialog.css";

/**
 * Registers the settings dialog as {@link OBJECT_SETTINGS_DIALOG} while the calling component
 * is mounted (a floor plan, 3D), which hands the new project state to `onChanged`; the
 * function returned opens it for the components `entityIds`, with `branch` for those on that
 * Model Branch, only to look at (#472). „Host auswählen“ of a promoted detail (#648) closes it
 * and hands the host to `select`.
 */
export function useObjectSettingsDialog(
  onChanged: (state: ProjectState) => void,
  select?: (entityIds: readonly string[]) => void,
): (entityIds: readonly string[], branch?: SettingsBranch) => void {
  const open = useDialogFor<SettingsTarget>({
    id: OBJECT_SETTINGS_DIALOG,
    title: "Einstellungen",
    component: (target) => (
      <HeldUnits>
        <ObjectSettingsDialog target={target} onChanged={onChanged} onSelect={select} />
      </HeldUnits>
    ),
  });
  return (entityIds, branch) => open({ entityIds, branch });
}

/**
 * Registers the dialog „Werkzeug-Voreinstellungen“ as {@link TOOL_PRESETS_DIALOG} while the
 * calling component is mounted (the tools of a floor plan); each tool opens it for its own
 * presets (see `useToolPresets`).
 */
export function useToolPresetsDialog(): void {
  useDialogFor<SettingsTarget>({
    id: TOOL_PRESETS_DIALOG,
    title: "Werkzeug-Voreinstellungen",
    // Saving the presets changes no project state.
    component: (target) => (
      <HeldUnits>
        <ObjectSettingsDialog target={target} onChanged={() => {}} />
      </HeldUnits>
    ),
  });
}

/** No components, the same list on every render: for the Werkzeug-Voreinstellungen. */
const NO_COMPONENTS: readonly string[] = [];

/** What the dialog shows, once it is loaded. */
interface Loaded {
  readonly parameters: readonly ParameterDefinition[];
  readonly values: readonly ObjectParameter[];
  /** The edges of the one slab selected (#322), else none. */
  readonly edges: readonly EdgeRow[];
  /** Where the one window or door selected reaches beyond its wall (ADR 0018), else none. */
  readonly protrusions: readonly Protrusion[];
  /** The window or door of the one promoted detail selected (#648), else `null`. */
  readonly host: PartHost | null;
}

/**
 * The settings dialog (Einstellungsdialog), registered as {@link OBJECT_SETTINGS_DIALOG},
 * like the settings of a component in ArchiCAD: it loads the values of the components
 * `target.entityIds` and the parameter list of the tool of the Tool Registry that draws them
 * from its {@link SettingsSource} and shows them as a {@link ParameterList}; a value the
 * components do not share starts empty. With a component no tool draws among them, e.g. a
 * Freiform, it has no fields and says „‹ID›“ hat keine Einstellungen, with only „Schließen“
 * (#557). A promoted detail (`part`) has settings without a tool (#648): only the fields of its own
 * detail, with several components those they share (see {@link partFields}), and for a single one
 * its host above them ({@link PartHostNote}). Everything stays in the dialog until OK. While a
 * field that applies holds no valid value, OK is greyed out.
 *
 * OK sends only the fields that were changed, as one `changeObjectParameters`, which is one
 * Undo Step „Einstellungen ändern“; without a change it only closes the dialog. Accepted,
 * the dialog closes and the new project state goes to `onChanged`; blocked or an error, it
 * stays open and shows the core's message. „Abbrechen“ and Escape close it without a
 * change. Keys typed in it stay there: no shortcut of the floor plan acts while it is open.
 * It is mounted only while it is open, so it loads anew every time.
 *
 * With `target.presetsOf` it is the dialog „Werkzeug-Voreinstellungen“
 * ({@link TOOL_PRESETS_DIALOG}): the fields of the same list that the presets of
 * that tool have (not the description of a component, #283), with them as their values,
 * a reference the project lacks shown empty. OK sends the changed fields as one
 * `saveToolPresets`, no change to the project and no Undo Step; saved, the dialog closes and
 * `target.onSaved` is called, an error keeps it open with the message.
 *
 * For one window or door with a type (#345) a value it overrides is marked, with „In Typ
 * übernehmen“ and „Auf Typ zurücksetzen“ at the field (see {@link ParameterList}), each done at
 * once as its own Undo Step. One window or door that reaches beyond its wall (ADR 0018) has the
 * small note of {@link ProtrusionNote} above its fields, whose „In Wand einpassen“ is done at
 * once as its own Undo Step and loads the values anew.
 *
 * With `target.branch` (#472, see {@link branchSource}) it shows the components of another Model
 * Branch only to look at: their values there (`branchObjectParameters`), the names and previews
 * of the CAD Attributes and Storeys there (`branchParameterList`, `branchCadAttributes`), their
 * kind, the edge angles and the note of {@link ProtrusionNote} from the scene of the branch, so
 * also a component only that branch has. Every field is locked, „Nur lesbar: <branch>“ stands
 * above them, and „Schließen“ is the only button: nothing in it writes.
 */
export function ObjectSettingsDialog({
  target,
  onChanged,
  onSelect,
}: {
  target: SettingsTarget;
  onChanged: (state: ProjectState) => void;
  /** Selects components in the view that opened it, for „Host auswählen“ (#648). */
  onSelect?: (entityIds: readonly string[]) => void;
}) {
  const backend = useBackend();
  const contract = useLayoutContract();
  const units = useUnits();
  const loadComponents = useComponentListLoader();
  const [loaded, setLoaded] = useState<Loaded | null>(null);
  const [form, setForm] = useState<ParameterForm>({});
  // Why the core did not change the settings, until the next try.
  const [refusal, setRefusal] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  // What the fields of the edge angles hold (#322).
  const [edgeTexts, setEdgeTexts] = useState<EdgeTexts>({});
  // The tool whose Werkzeug-Voreinstellungen it shows; `null` for components.
  const presetsOf = "presetsOf" in target ? target.presetsOf : null;
  const entityIds = "presetsOf" in target ? NO_COMPONENTS : target.entityIds;
  const branch = "presetsOf" in target ? undefined : target.branch;
  const source = useMemo(
    () =>
      branch === undefined
        ? projectSource(backend, loadComponents)
        : branchSource(backend, branch),
    [backend, branch, loadComponents],
  );
  const { readOnly } = source;
  const edges = loaded?.edges ?? [];
  const protrusions = loaded?.protrusions ?? [];
  const host = loaded?.host ?? null;
  // Nothing to confirm: only to look at, or nothing loaded, e.g. of a component without settings.
  const onlyClose = readOnly !== null || (loaded === null && refusal !== null);
  const close = () =>
    contract.closeDialog(presetsOf === null ? OBJECT_SETTINGS_DIALOG : TOOL_PRESETS_DIALOG);

  useEffect(() => {
    let current = true;
    const fields =
      presetsOf === null ? componentFields(source, entityIds) : presetFields(backend, presetsOf);
    void fields.then((result) => {
      if (!current) {
        return;
      }
      if (result.status === "error") {
        setRefusal(result.error.message);
        return;
      }
      setLoaded(result.data);
      setForm(initialForm(result.data.parameters, result.data.values, units));
      setEdgeTexts(initialEdgeTexts(result.data.edges));
    });
    return () => {
      current = false;
    };
  }, [backend, source, entityIds, presetsOf, units]);

  const settings =
    loaded === null ? null : changedSettings(loaded.parameters, loaded.values, form, units);
  const angles = changedAngles(edges, edgeTexts);

  async function confirm(event: FormEvent) {
    event.preventDefault();
    if (readOnly !== null || busy || settings === null || angles === null) {
      return;
    }
    if (settings.length === 0 && angles.length === 0) {
      close();
      return;
    }
    setBusy(true);
    setRefusal(null);
    if ("presetsOf" in target) {
      try {
        const saved = await backend.saveToolPresets(target.presetsOf, settings);
        if (saved.status === "error") {
          setRefusal(saved.error.message);
        } else {
          close();
          target.onSaved();
        }
      } finally {
        setBusy(false);
      }
      return;
    }
    try {
      // The core's message stays in the dialog, not in a toast.
      const handleChange = changeHandler(onChanged, setRefusal);
      if (settings.length > 0) {
        const result = await backend.changeObjectParameters([...entityIds], settings);
        if (handleChange(result) !== "accepted") {
          return;
        }
      }
      // The edge angles are one Undo Step „Kantenwinkel setzen“ of their own.
      if (angles.length > 0) {
        const result = await backend.editSlabOutline({
          slabId: entityIds[0],
          ring: { kind: "outline" },
          operation: { kind: "setEdgeAngles", angles },
        });
        if (handleChange(result) !== "accepted") {
          return;
        }
      }
      close();
    } finally {
      setBusy(false);
    }
  }

  // „In Typ übernehmen“ and „Auf Typ zurücksetzen“ at a value of the one window or door
  // (#345): each its own Undo Step at once; the values load anew, the field shows what the
  // window has now and keeps nothing typed into it, the other fields keep theirs.
  async function typeValue(key: string, take: boolean) {
    if (busy || loaded === null) {
      return;
    }
    setBusy(true);
    setRefusal(null);
    try {
      const value = { entityId: entityIds[0], key };
      const result = take ? await backend.takeIntoType(value) : await backend.resetToType(value);
      if (changeHandler(onChanged, setRefusal)(result) !== "accepted") {
        return;
      }
      const values = await source.values(entityIds);
      if (values.status === "error") {
        setRefusal(values.error.message);
        return;
      }
      setLoaded({ ...loaded, values: values.data });
      const shown = initialForm(loaded.parameters, values.data, units);
      setForm((current) => ({ ...current, [key]: shown[key] ?? "" }));
    } finally {
      setBusy(false);
    }
  }

  // „In Wand einpassen“ of the one window or door at the note (ADR 0018): its own Undo Step at
  // once; the values and the note load anew, the fields keep nothing typed into them.
  async function fit() {
    if (busy || loaded === null) {
      return;
    }
    setBusy(true);
    setRefusal(null);
    try {
      const [entityId] = entityIds;
      const result = await backend.fitOpenings([entityId]);
      if (changeHandler(onChanged, setRefusal)(result) !== "accepted") {
        return;
      }
      const [values, directions] = await Promise.all([
        source.values(entityIds),
        openingProtrusions(source, entityId),
      ]);
      if (values.status === "error") {
        setLoaded({ ...loaded, protrusions: directions });
        setRefusal(values.error.message);
        return;
      }
      setLoaded({ ...loaded, values: values.data, protrusions: directions });
      setForm(initialForm(loaded.parameters, values.data, units));
    } finally {
      setBusy(false);
    }
  }

  return (
    <form className="dialog-form settings-form" onSubmit={(event) => void confirm(event)}>
      {readOnly === null ? null : (
        <p className="settings-read-only" role="note">
          Nur lesbar: {readOnly}
        </p>
      )}
      {protrusions.length === 0 ? null : (
        <ProtrusionNote
          directions={protrusions}
          disabled={busy}
          onFit={readOnly === null ? () => void fit() : undefined}
        />
      )}
      {host === null ? null : (
        <PartHostNote
          host={host}
          onSelect={
            onSelect === undefined
              ? undefined
              : () => {
                  close();
                  onSelect([host.id]);
                }
          }
        />
      )}
      {loaded === null ? null : (
        <ParameterList
          parameters={loaded.parameters}
          values={loaded.values}
          form={form}
          branch={readOnly ?? undefined}
          markInherited={host !== null}
          onEdit={(key, text) => setForm((current) => editedForm(current, key, text, units))}
          typeValues={
            readOnly !== null || entityIds.length !== 1
              ? undefined
              : {
                  onTake: (key) => void typeValue(key, true),
                  onReset: (key) => void typeValue(key, false),
                }
          }
        />
      )}
      {edges.length === 0 ? null : (
        <SlabEdgeAngles
          rows={edges}
          texts={edgeTexts}
          readOnly={readOnly !== null}
          onEdit={(key, text) => setEdgeTexts((current) => ({ ...current, [key]: text }))}
        />
      )}
      {refusal === null ? null : (
        <p className="dialog-refusal" role="alert">
          {refusal}
        </p>
      )}
      <div className="dialog-buttons">
        {onlyClose ? null : (
          <button
            type="submit"
            className="btn primary"
            disabled={busy || settings === null || angles === null}
          >
            OK
          </button>
        )}
        <button type="button" className="btn" onClick={close}>
          {onlyClose ? "Schließen" : "Abbrechen"}
        </button>
      </div>
    </form>
  );
}

/**
 * The fields of the components `entityIds` of `source`: the parameter list of the tool that draws
 * the first one (see `toolOfKind`) and their values, and for a single one what that tool adds
 * to them ({@link DrawnComponent.settingsExtra}). With promoted details among them the fields of
 * {@link partFields} (#648). An error if no tool draws one of the others, e.g. a Freiform, which
 * has no settings, like the core answers for it.
 */
async function componentFields(
  source: SettingsSource,
  entityIds: readonly string[],
): Promise<Result<Loaded, ErrorMessage>> {
  const kinds = await source.kinds(entityIds);
  if (kinds.status === "error") {
    return kinds;
  }
  const drawn = kinds.data.map((kind) => (kind === null ? undefined : toolOfKind(kind)?.draws));
  const isPart = kinds.data.map((kind) => kind === PART);
  const without = entityIds.filter((_, index) => drawn[index] === undefined && !isPart[index]);
  if (without.length === 0 && isPart.includes(true)) {
    return withParts(source, entityIds, kinds.data);
  }
  const [first] = drawn;
  if (first === undefined || without.length > 0) {
    const names = without.map((id) => `„${id}“`).join(", ");
    const have = without.length === 1 ? "hat" : "haben";
    return { status: "error", error: { message: `${names} ${have} keine Einstellungen.` } };
  }
  const extra = entityIds.length === 1 ? first.settingsExtra : undefined;
  const [parameters, values, edges, protrusions] = await Promise.all([
    source.parameterList(first.kind),
    source.values(entityIds),
    extra === "edgeAngles" ? slabRows(source, entityIds[0]) : [],
    extra === "protrusions" ? openingProtrusions(source, entityIds[0]) : [],
  ]);
  if (parameters.status === "error") {
    return parameters;
  }
  if (values.status === "error") {
    return values;
  }
  return {
    status: "ok",
    data: { parameters: parameters.data, values: values.data, edges, protrusions, host: null },
  };
}

/** The fields of `entityIds` of the kinds `kinds`, promoted details among them (#648). */
async function withParts(
  source: SettingsSource,
  entityIds: readonly string[],
  kinds: readonly (string | null)[],
): Promise<Result<Loaded, ErrorMessage>> {
  const otherKinds = [...new Set(kinds)].filter((kind) => kind !== null && kind !== PART);
  const lists = await Promise.all(otherKinds.map((kind) => source.parameterList(kind as string)));
  const others: ParameterDefinition[][] = [];
  for (const list of lists) {
    if (list.status === "error") {
      return list;
    }
    others.push(list.data);
  }
  const partIds = entityIds.filter((_, index) => kinds[index] === PART);
  const [fields, host] = await Promise.all([
    partFields(source, partIds, others, entityIds),
    entityIds.length === 1 ? partHost(source, entityIds[0]) : null,
  ]);
  if (fields.status === "error") {
    return fields;
  }
  if (host?.status === "error") {
    return host;
  }
  return {
    status: "ok",
    data: { ...fields.data, edges: [], protrusions: [], host: host?.data ?? null },
  };
}

/**
 * The fields of the Werkzeug-Voreinstellungen of `tool`: those of its parameter list the presets
 * have, a reference the project lacks as none. A Storey the component must have (the Top Storey
 * of a stair, #609) is no field: it goes with where the component is drawn, not with the presets.
 */
async function presetFields(
  backend: BackendClient,
  tool: string,
): Promise<Result<Loaded, ErrorMessage>> {
  const [parameters, values] = await Promise.all([
    backend.parameterList(tool),
    presetValues(backend, tool),
  ]);
  if (parameters.status === "error") {
    return parameters;
  }
  if (values.status === "error") {
    return values;
  }
  const shown = withKnownReferences(parameters.data, values.data);
  const fields = parameters.data.filter(
    ({ key, kind, optional }) =>
      shown.some((value) => value.key === key) && (kind !== "storey" || optional),
  );
  return {
    status: "ok",
    data: { parameters: fields, values: shown, edges: [], protrusions: [], host: null },
  };
}

/** The rows of the edges of the slab `slabId` of `source`, none if it has no scene. */
async function slabRows(source: SettingsSource, slabId: string): Promise<readonly EdgeRow[]> {
  const slab = (await source.scenes())
    .flatMap((scene) => scene.slabs ?? [])
    .find((candidate) => candidate.entityId === slabId);
  return slab === undefined ? [] : edgeRows(slab);
}

/**
 * The directions in which the window or door `entityId` reaches beyond its wall, as the scenes
 * of `source` have them (ADR 0018); none if it lies whole in it or has no scene.
 */
async function openingProtrusions(
  source: SettingsSource,
  entityId: string,
): Promise<readonly Protrusion[]> {
  const opening = (await source.scenes())
    .flatMap((scene) => scene.openings ?? [])
    .find((candidate) => candidate.entityId === entityId);
  return opening?.protrudes ?? [];
}

/** The Werkzeug-Voreinstellungen of `tool` as the values of the dialog, never „verschieden“. */
async function presetValues(
  backend: BackendClient,
  tool: string,
): Promise<Result<ObjectParameter[], ErrorMessage>> {
  const presets = await backend.toolPresets(tool);
  if (presets.status === "error") {
    return presets;
  }
  return {
    status: "ok",
    data: presets.data.map(({ key, value }) => ({ key, value, varied: false })),
  };
}

/**
 * `values` with every reference to a CAD Attribute or Storey that is none of the options of
 * its field as none, so its field shows empty until one is chosen.
 */
function withKnownReferences(
  parameters: readonly ParameterDefinition[],
  values: readonly ObjectParameter[],
): ObjectParameter[] {
  return values.map((value) => {
    const parameter = parameters.find((candidate) => candidate.key === value.key);
    const reference = parameter?.kind === "cadAttribute" || parameter?.kind === "storey";
    const known = parameter?.options.some((option) => option.value === value.value) ?? false;
    return reference && value.value !== null && !known ? { ...value, value: null } : value;
  });
}
