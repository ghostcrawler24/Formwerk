import { useEffect, useRef, useState, type FormEvent } from "react";

import type {
  BackendClient,
  ErrorMessage,
  ObjectParameter,
  ParameterDefinition,
  ProjectState,
  Protrusion,
  Result,
  StoreyScene,
} from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import { useDialogFor, useLayoutContract } from "../layout/contract";
import { changeHandler } from "./Changes";
import { useComponentListLoader, type ComponentListLoader } from "./ComponentListSource";
import { changedSettings, editedForm, initialForm, type ParameterForm } from "./ParameterForm";
import { ParameterList } from "./ParameterList";
import { ProtrusionNote } from "./ProtrusionNote";
import { changedAngles, edgeRows, initialEdgeTexts, SlabEdgeAngles, type EdgeRow, type EdgeTexts } from "./SlabEdgeAngles";
import { useUnits } from "./Units";
import "./ObjectSettingsDialog.css";

/** The id of the settings dialog with the layout contract. */
export const OBJECT_SETTINGS_DIALOG = "object-settings";

/**
 * The id of the dialog „Werkzeug-Voreinstellungen“ with the layout contract, and of its
 * action: the settings dialog for the presets of a tool instead of components.
 */
export const TOOL_PRESETS_DIALOG = "tool-presets";

/** What the settings dialog shows: the components and the tool whose parameter list they have. */
export interface SettingsTarget {
  /** The type of the components, which names their parameter list, e.g. `wall`. */
  readonly tool: string;
  /**
   * The IDs of the components, at least one; none for the Werkzeug-Voreinstellungen of
   * `tool`.
   */
  readonly entityIds: readonly string[];
  /** For the Werkzeug-Voreinstellungen: called once they were saved. */
  readonly onPresetsSaved?: () => void;
  /** For components on another Model Branch, only to look at (#472). */
  readonly branch?: SettingsBranch;
}

/** The Model Branch whose components the settings dialog shows only to look at (#472). */
export interface SettingsBranch {
  readonly name: string;
  /** The floor plan of the branch that shows the components (`branchScene`). */
  readonly scene: StoreyScene;
}

/**
 * Registers the settings dialog as {@link OBJECT_SETTINGS_DIALOG} while the calling component
 * is mounted (a floor plan, 3D), which hands the new project state to `onChanged`; the
 * function returned opens it for the components `entityIds`, with `branch` for those on that
 * Model Branch, only to look at (#472).
 */
export function useObjectSettingsDialog(
  onChanged: (state: ProjectState) => void,
): (entityIds: readonly string[], branch?: SettingsBranch) => void {
  const open = useDialogFor<SettingsTarget>({
    id: OBJECT_SETTINGS_DIALOG,
    title: "Einstellungen",
    component: (target) => <ObjectSettingsDialog target={target} onChanged={onChanged} />,
  });
  // The tool is the type of the components, resolved by the dialog (walls and slabs).
  return (entityIds, branch) => open({ tool: "", entityIds, branch });
}

/**
 * Registers the dialog „Werkzeug-Voreinstellungen“ as {@link TOOL_PRESETS_DIALOG} while the
 * calling component is mounted (the tool that has them); the function returned opens it for
 * the presets of `tool`, and calls `onPresetsSaved` once they were saved.
 */
export function useToolPresetsDialog(): (tool: string, onPresetsSaved: () => void) => void {
  const open = useDialogFor<SettingsTarget>({
    id: TOOL_PRESETS_DIALOG,
    title: "Werkzeug-Voreinstellungen",
    // Saving the presets changes no project state.
    component: (target) => <ObjectSettingsDialog target={target} onChanged={() => {}} />,
  });
  return (tool, onPresetsSaved) => open({ tool, entityIds: [], onPresetsSaved });
}

/** The parameter list and values once they are loaded. */
interface Loaded {
  parameters: ParameterDefinition[];
  values: ObjectParameter[];
}

/**
 * The settings dialog (Einstellungsdialog), registered as {@link OBJECT_SETTINGS_DIALOG},
 * like the settings of a component in ArchiCAD: it loads the parameter list of
 * `target.tool` and the values of the components `target.entityIds` from the backend and
 * shows them as a {@link ParameterList}; a value the components do not share starts empty.
 * Everything stays in the dialog until OK. While a field that applies holds no valid value,
 * OK is greyed out.
 *
 * OK sends only the fields that were changed, as one `changeObjectParameters`, which is one
 * Undo Step „Einstellungen ändern“; without a change it only closes the dialog. Accepted,
 * the dialog closes and the new project state goes to `onChanged`; blocked or an error, it
 * stays open and shows the core's message. „Abbrechen“ and Escape close it without a
 * change. Keys typed in it stay there: no shortcut of the floor plan acts while it is open.
 * It is mounted only while it is open, so it loads anew every time.
 *
 * Without `target.entityIds` it is the dialog „Werkzeug-Voreinstellungen“
 * ({@link TOOL_PRESETS_DIALOG}): the fields of the same list that the presets of
 * `target.tool` have (not the description of a component, #283), with them as their values,
 * a reference the project lacks shown empty. OK sends the changed fields as one
 * `saveToolPresets`, no change to the project and no Undo Step; saved, the dialog closes and
 * `target.onPresetsSaved` is called, an error keeps it open with the message.
 *
 * For one window or door with a type (#345) a value it overrides is marked, with „In Typ
 * übernehmen“ and „Auf Typ zurücksetzen“ at the field (see {@link ParameterList}), each done at
 * once as its own Undo Step. One window or door that reaches beyond its wall (ADR 0018) has the
 * small note of {@link ProtrusionNote} above its fields, whose „In Wand einpassen“ is done at
 * once as its own Undo Step and loads the values anew.
 *
 * With `target.branch` (#472) it shows the components of another Model Branch only to look at:
 * their values there (`branchObjectParameters`), the names and previews of the CAD Attributes and
 * Storeys there (`branchParameterList`, `branchCadAttributes`), their kind, the edge angles and
 * the note of {@link ProtrusionNote} from the scene of the branch, so also a component only that
 * branch has. Every field is locked, „Nur lesbar: <branch>“ stands above them, and „Schließen“ is
 * the only button: nothing in it writes.
 */
export function ObjectSettingsDialog({
  target,
  onChanged,
}: {
  target: SettingsTarget;
  onChanged: (state: ProjectState) => void;
}) {
  const backend = useBackend();
  const contract = useLayoutContract();
  const units = useUnits();
  // The one of the state shown now: a new state must not load the fields anew under the user.
  const loadComponents = useComponentListLoader();
  const currentLoadComponents = useRef(loadComponents);
  useEffect(() => {
    currentLoadComponents.current = loadComponents;
  }, [loadComponents]);
  const [loaded, setLoaded] = useState<Loaded | null>(null);
  const [form, setForm] = useState<ParameterForm>({});
  // Why the core did not change the settings, until the next try.
  const [refusal, setRefusal] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  // The edges of the one slab selected (#322): their rows and what the fields hold.
  const [edges, setEdges] = useState<readonly EdgeRow[]>([]);
  const [edgeTexts, setEdgeTexts] = useState<EdgeTexts>({});
  // Where the one window or door selected reaches beyond its wall (ADR 0018).
  const [protrusions, setProtrusions] = useState<readonly Protrusion[]>([]);
  const presets = target.entityIds.length === 0;
  const { branch } = target;
  const close = () => contract.closeDialog(presets ? TOOL_PRESETS_DIALOG : OBJECT_SETTINGS_DIALOG);

  useEffect(() => {
    let current = true;
    void (async () => {
      const tool =
        target.tool !== ""
          ? target.tool
          : branch !== undefined
            ? toolInScene(branch.scene, target.entityIds[0])
            : await toolOf(currentLoadComponents.current, target.entityIds);
      return Promise.all([
        branch !== undefined
          ? backend.branchParameterList(branch.name, tool)
          : backend.parameterList(tool),
        presets
          ? presetValues(backend, tool)
          : branch !== undefined
            ? backend.branchObjectParameters(branch.name, [...target.entityIds])
            : backend.objectParameters([...target.entityIds]),
        // Edge angles belong to a single slab, not to the presets or several slabs.
        !presets && tool === "slab" && target.entityIds.length === 1
          ? slabRows(backend, target.entityIds[0], branch)
          : [],
        // So does reaching beyond the wall to a single window or door.
        !presets && OPENING_TOOLS.includes(tool) && target.entityIds.length === 1
          ? openingProtrusions(backend, target.entityIds[0], branch)
          : [],
      ]);
    })().then(([parameters, values, rows, directions]) => {
      if (!current) {
        return;
      }
      if (parameters.status === "error") {
        setRefusal(parameters.error.message);
      } else if (values.status === "error") {
        setRefusal(values.error.message);
      } else {
        const shown = presets ? withKnownReferences(parameters.data, values.data) : values.data;
        const fields = presets
          ? parameters.data.filter(({ key }) => shown.some((value) => value.key === key))
          : parameters.data;
        setLoaded({ parameters: fields, values: shown });
        setForm(initialForm(fields, shown, units));
        setEdges(rows);
        setEdgeTexts(initialEdgeTexts(rows));
        setProtrusions(directions);
      }
    });
    return () => {
      current = false;
    };
  }, [backend, target, branch, units, presets]);

  const settings =
    loaded === null ? null : changedSettings(loaded.parameters, loaded.values, form, units);
  const angles = changedAngles(edges, edgeTexts);

  async function confirm(event: FormEvent) {
    event.preventDefault();
    if (branch !== undefined || busy || settings === null || angles === null) {
      return;
    }
    if (settings.length === 0 && angles.length === 0) {
      close();
      return;
    }
    setBusy(true);
    setRefusal(null);
    if (presets) {
      try {
        const saved = await backend.saveToolPresets(target.tool, settings);
        if (saved.status === "error") {
          setRefusal(saved.error.message);
        } else {
          close();
          target.onPresetsSaved?.();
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
        const result = await backend.changeObjectParameters([...target.entityIds], settings);
        if (handleChange(result) !== "accepted") {
          return;
        }
      }
      // The edge angles are one Undo Step „Kantenwinkel setzen“ of their own.
      if (angles.length > 0) {
        const result = await backend.editSlabOutline({
          slabId: target.entityIds[0],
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
      const value = { entityId: target.entityIds[0], key };
      const result = take ? await backend.takeIntoType(value) : await backend.resetToType(value);
      if (changeHandler(onChanged, setRefusal)(result) !== "accepted") {
        return;
      }
      const values = await backend.objectParameters([...target.entityIds]);
      if (values.status === "error") {
        setRefusal(values.error.message);
        return;
      }
      setLoaded({ parameters: loaded.parameters, values: values.data });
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
      const [entityId] = target.entityIds;
      const result = await backend.fitOpenings([entityId]);
      if (changeHandler(onChanged, setRefusal)(result) !== "accepted") {
        return;
      }
      const [values, directions] = await Promise.all([
        backend.objectParameters([...target.entityIds]),
        openingProtrusions(backend, entityId),
      ]);
      setProtrusions(directions);
      if (values.status === "error") {
        setRefusal(values.error.message);
        return;
      }
      setLoaded({ parameters: loaded.parameters, values: values.data });
      setForm(initialForm(loaded.parameters, values.data, units));
    } finally {
      setBusy(false);
    }
  }

  return (
    <form className="dialog-form settings-form" onSubmit={(event) => void confirm(event)}>
      {branch === undefined ? null : (
        <p className="settings-read-only" role="note">
          Nur lesbar: {branch.name}
        </p>
      )}
      {protrusions.length === 0 ? null : (
        <ProtrusionNote
          directions={protrusions}
          disabled={busy}
          onFit={branch === undefined ? () => void fit() : undefined}
        />
      )}
      {loaded === null ? null : (
        <ParameterList
          parameters={loaded.parameters}
          values={loaded.values}
          form={form}
          branch={branch?.name}
          onEdit={(key, text) => setForm((current) => editedForm(current, key, text, units))}
          typeValues={
            presets || branch !== undefined || target.entityIds.length !== 1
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
          readOnly={branch !== undefined}
          onEdit={(key, text) => setEdgeTexts((current) => ({ ...current, [key]: text }))}
        />
      )}
      {refusal === null ? null : (
        <p className="dialog-refusal" role="alert">
          {refusal}
        </p>
      )}
      <div className="dialog-buttons">
        {branch !== undefined ? null : (
          <button type="submit" className="btn primary" disabled={busy || settings === null || angles === null}>
            OK
          </button>
        )}
        <button type="button" className="btn" onClick={close}>
          {branch !== undefined ? "Schließen" : "Abbrechen"}
        </button>
      </div>
    </form>
  );
}

/** The kinds of the Bauteil-Liste with a parameter list of their own besides the wall. */
const TOOLS_OF_KINDS: readonly string[] = ["slab", "window", "door"];

/** The kinds that are openings of a wall, which may reach beyond it (ADR 0018). */
const OPENING_TOOLS: readonly string[] = ["window", "door"];

/**
 * The tool whose parameter list the components `entityIds` have: `slab` if the first one is
 * a slab of the Bauteil-Liste (#305), `window` for a window (#332), `door` for a door (#335),
 * else `wall`.
 */
async function toolOf(
  loadComponents: ComponentListLoader,
  entityIds: readonly string[],
): Promise<string> {
  const components = await loadComponents();
  const first =
    components.status === "ok"
      ? components.data.find((component) => component.id === entityIds[0])
      : undefined;
  return first !== undefined && TOOLS_OF_KINDS.includes(first.objectType) ? first.objectType : "wall";
}

/** The tool like {@link toolOf} of the component `entityId` that `scene` of a branch shows. */
function toolInScene(scene: StoreyScene, entityId: string): string {
  if (scene.slabs?.some((slab) => slab.entityId === entityId)) {
    return "slab";
  }
  return scene.openings?.find((opening) => opening.entityId === entityId)?.kind ?? "wall";
}

/** The scenes the dialog reads: that of `branch`, else those of the project, none on an error. */
async function scenesOf(
  backend: BackendClient,
  branch: SettingsBranch | undefined,
): Promise<readonly StoreyScene[]> {
  if (branch !== undefined) {
    return [branch.scene];
  }
  const state = await backend.projectState();
  return state.status === "ok" ? state.data.scenes : [];
}

/** The rows of the edges of the slab `slabId` in the project or on `branch`, none if it has no scene. */
async function slabRows(
  backend: BackendClient,
  slabId: string,
  branch: SettingsBranch | undefined,
): Promise<EdgeRow[]> {
  const slab = (await scenesOf(backend, branch))
    .flatMap((scene) => scene.slabs ?? [])
    .find((candidate) => candidate.entityId === slabId);
  return slab === undefined ? [] : edgeRows(slab);
}

/**
 * The directions in which the window or door `entityId` reaches beyond its wall, as the scene
 * of the project or of `branch` has them (ADR 0018); none if it lies whole in it or has no scene.
 */
async function openingProtrusions(
  backend: BackendClient,
  entityId: string,
  branch?: SettingsBranch,
): Promise<readonly Protrusion[]> {
  const opening = (await scenesOf(backend, branch))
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
