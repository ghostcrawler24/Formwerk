import { memo, useEffect, useMemo, useState, type FormEvent } from "react";

import type {
  ObjectParameter,
  ParameterDefinition,
  ParameterSetting,
  ParameterValue,
  ProjectState,
  ProjectUnits,
  ProjectViewOverride,
} from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import { useDialogFor, useLayoutContract, useOpenDialog } from "../layout/contract";
import { useProject } from "../project/ProjectContext";
import { changeHandler } from "./Changes";
import type { ContextMenuItem } from "./ContextMenu";
import { LockableButton } from "./LockableButton";
import { fieldValue, initialForm, isInvalid, type ParameterForm } from "./ParameterForm";
import { ParameterList } from "./ParameterList";
import { useUnits } from "./Units";
import "./ViewAppearanceDialog.css";

/** The id of the dialog „Darstellung in dieser View“ (#592) with the layout contract. */
export const VIEW_APPEARANCE_DIALOG = "view-appearance";

/** What the dialog is opened for: the components `entityIds` in the floor plan View `viewId`. */
export interface ViewAppearanceTarget {
  readonly viewId: string;
  readonly entityIds: readonly string[];
}

/**
 * Registers the dialog „Darstellung in dieser View“ while the project is open: the floor plans
 * open it from their context menu, the Navigator from its section *View Overrides* (see
 * {@link useOpenViewAppearance}).
 */
export const ViewAppearanceDialogHost = memo(function ViewAppearanceDialogHost({
  onChanged,
}: {
  onChanged: (state: ProjectState) => void;
}) {
  useDialogFor<ViewAppearanceTarget | undefined>({
    id: VIEW_APPEARANCE_DIALOG,
    title: "Darstellung in dieser View",
    component: (target) =>
      target === undefined ? <></> : <ViewAppearanceDialog target={target} onChanged={onChanged} />,
  });
  return null;
});

const viewOverridesOf = (project: ProjectState) => project.viewOverrides;
const viewsOf = (project: ProjectState) => project.views;

/** The function that opens the dialog; the workspace registers it ({@link ViewAppearanceDialogHost}). */
export function useOpenViewAppearance(): (target: ViewAppearanceTarget) => void {
  return useOpenDialog<ViewAppearanceTarget | undefined>(VIEW_APPEARANCE_DIALOG);
}

/**
 * The entry „Darstellung in dieser View…“ of the context menu of a floor plan (#592), which does
 * `run`; greyed out with the reason `impossible`, e.g. on another branch, `null` where it works.
 */
export function viewAppearanceItem(impossible: string | null, run: () => void): ContextMenuItem {
  return {
    id: "view-appearance",
    label: "Darstellung in dieser View…",
    impossible: impossible ?? undefined,
    run,
  };
}

/**
 * The dialog „Darstellung in dieser View“: the fields of a View Override as the core lists them
 * (Sichtbarkeit, Stift, Farbe, Füllung, Linientyp), each empty where the View says nothing of it
 * and „verschieden“ where the components do not agree. OK sets only the fields touched, for all
 * of them in one Undo Step, and an emptied field goes; without any it only closes. „Zurücksetzen“
 * removes the View Overrides of the components at once and closes, greyed out where there is
 * none. The components themselves never change. What the core refuses stays in the dialog, open
 * with its message.
 */
function ViewAppearanceDialog({
  target: { viewId, entityIds },
  onChanged,
}: {
  target: ViewAppearanceTarget;
  onChanged: (state: ProjectState) => void;
}) {
  const backend = useBackend();
  const contract = useLayoutContract();
  const viewOverrides = useProject(viewOverridesOf);
  const views = useProject(viewsOf);
  const units = useUnits();
  const [parameters, setParameters] = useState<readonly ParameterDefinition[] | null>(null);
  // The fields touched, with their texts.
  const [edited, setEdited] = useState<ParameterForm>({});
  // Why the core did not do it, until the next try.
  const [refusal, setRefusal] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    let current = true;
    void backend.viewOverrideParameters().then((result) => {
      if (!current) {
        return;
      }
      if (result.status === "ok") {
        setParameters(result.data);
      } else {
        setRefusal(result.error.message);
      }
    });
    return () => {
      current = false;
    };
  }, [backend]);

  const own = useMemo(
    () => overridesOf(viewOverrides, viewId, entityIds),
    [viewOverrides, viewId, entityIds],
  );
  const values = useMemo(
    () => commonValues(parameters ?? [], own, entityIds),
    [parameters, own, entityIds],
  );
  const form = { ...initialForm(parameters ?? [], values, units), ...edited };
  const settings =
    parameters === null ? null : editedSettings(parameters, values, edited, units);
  const viewName = views?.find(({ id }) => id === viewId)?.name || viewId;
  const of = entityIds.length === 1 ? entityIds[0] : `${entityIds.length} Bauteile`;
  const close = () => contract.closeDialog(VIEW_APPEARANCE_DIALOG);

  /** Runs `change` and closes the dialog once the core accepted it. */
  async function run(change: () => ReturnType<typeof backend.setViewOverride>) {
    if (busy) {
      return;
    }
    setBusy(true);
    setRefusal(null);
    try {
      if (changeHandler(onChanged, setRefusal)(await change()) === "accepted") {
        close();
      }
    } finally {
      setBusy(false);
    }
  }

  const confirm = (event: FormEvent) => {
    event.preventDefault();
    if (settings === null) {
      return;
    }
    if (settings.length === 0) {
      close();
      return;
    }
    void run(() => backend.setViewOverride(viewId, [...entityIds], settings));
  };

  return (
    <form className="dialog-form view-appearance-form" onSubmit={confirm}>
      <p className="dialog-note">
        {`${of} in der View ${viewName}. Nur die Zeichnung ändert sich, nie das Bauteil.`}
      </p>
      {parameters === null ? null : (
        <ParameterList
          parameters={parameters}
          // A field touched is no longer „verschieden“: empty, it is removed from all of them.
          values={values.map((value) => (value.key in edited ? { ...value, varied: false } : value))}
          form={form}
          onEdit={(key, text) => setEdited((current) => ({ ...current, [key]: text }))}
        />
      )}
      {refusal === null ? null : (
        <p className="dialog-refusal" role="alert">
          {refusal}
        </p>
      )}
      <div className="dialog-buttons">
        <LockableButton
          type="button"
          className="btn view-appearance-reset"
          title="Entfernt die Darstellung in dieser View: Es gelten wieder Stiftset, Umbau-Filter und Override-Regeln"
          disabled={busy || own.length === 0}
          onClick={() => void run(() => backend.resetViewOverrides(viewId, [...entityIds]))}
        >
          Zurücksetzen
        </LockableButton>
        <LockableButton
          type="submit"
          className="btn primary"
          disabled={busy || settings === null}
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

/** Those of `overrides` that draw one of the components `entityIds` in the View `viewId`. */
function overridesOf(
  overrides: readonly ProjectViewOverride[] | undefined,
  viewId: string,
  entityIds: readonly string[],
): readonly ProjectViewOverride[] {
  return (overrides ?? []).filter(
    (override) =>
      override.viewId === viewId &&
      override.entityId !== null &&
      entityIds.includes(override.entityId),
  );
}

/**
 * The value of each of `parameters` in the `overrides` of the components `entityIds`: `null`
 * where none says something, `varied` where they do not agree. Of two of the same component, as a
 * merge may leave them, the later one counts field by field, and its pen brings its own colour.
 */
function commonValues(
  parameters: readonly ParameterDefinition[],
  overrides: readonly ProjectViewOverride[],
  entityIds: readonly string[],
): ObjectParameter[] {
  const looks = entityIds.map((entityId) => {
    const look = new Map<string, ParameterValue | null>();
    for (const { values } of overrides.filter((override) => override.entityId === entityId)) {
      if (values.some(({ key }) => key === "pen")) {
        look.delete("color");
      }
      values.forEach(({ key, value }) => look.set(key, value));
    }
    return look;
  });
  return parameters.map(({ key }) => {
    const value = looks[0]?.get(key) ?? null;
    const varied = looks.some((look) => (look.get(key) ?? null) !== value);
    return { key, value: varied ? null : value, varied };
  });
}

/**
 * What OK sends: the fields of `edited` whose value is another than before, an empty one as
 * `null`; `null` while one of them holds no valid value.
 */
function editedSettings(
  parameters: readonly ParameterDefinition[],
  values: readonly ObjectParameter[],
  edited: ParameterForm,
  units: ProjectUnits,
): ParameterSetting[] | null {
  const settings: ParameterSetting[] = [];
  for (const parameter of parameters.filter(({ key }) => key in edited)) {
    if (isInvalid(parameter, values, edited, units)) {
      return null;
    }
    const value = fieldValue(parameter, edited, units) ?? null;
    const before = values.find(({ key }) => key === parameter.key);
    if (before === undefined || before.varied || before.value !== value) {
      settings.push({ key: parameter.key, value });
    }
  }
  return settings;
}
