import { useEffect, useState, type FormEvent } from "react";

import type { ObjectParameter, ParameterDefinition, ProjectState } from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import { useLayoutContract } from "../layout/contract";
import { changeHandler } from "./Changes";
import { changedSettings, initialForm, type ParameterForm } from "./ParameterForm";
import { ParameterList } from "./ParameterList";
import { useUnits } from "./Units";

/** The id of the settings dialog with the layout contract. */
export const OBJECT_SETTINGS_DIALOG = "object-settings";

/** What the settings dialog shows: the components and the tool whose parameter list they have. */
export interface SettingsTarget {
  /** The type of the components, which names their parameter list, e.g. `wall`. */
  readonly tool: string;
  /** The IDs of the components, at least one. */
  readonly entityIds: readonly string[];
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
  const [loaded, setLoaded] = useState<Loaded | null>(null);
  const [form, setForm] = useState<ParameterForm>({});
  // Why the core did not change the settings, until the next try.
  const [refusal, setRefusal] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const close = () => contract.closeDialog(OBJECT_SETTINGS_DIALOG);

  useEffect(() => {
    let current = true;
    void Promise.all([
      backend.parameterList(target.tool),
      backend.objectParameters([...target.entityIds]),
    ]).then(([parameters, values]) => {
      if (!current) {
        return;
      }
      if (parameters.status === "error") {
        setRefusal(parameters.error.message);
      } else if (values.status === "error") {
        setRefusal(values.error.message);
      } else {
        setLoaded({ parameters: parameters.data, values: values.data });
        setForm(initialForm(parameters.data, values.data, units));
      }
    });
    return () => {
      current = false;
    };
  }, [backend, target, units]);

  const settings =
    loaded === null ? null : changedSettings(loaded.parameters, loaded.values, form, units);

  async function confirm(event: FormEvent) {
    event.preventDefault();
    if (busy || settings === null) {
      return;
    }
    if (settings.length === 0) {
      close();
      return;
    }
    setBusy(true);
    setRefusal(null);
    try {
      // The core's message stays in the dialog, not in a toast.
      const handleChange = changeHandler(onChanged, setRefusal);
      const result = await backend.changeObjectParameters([...target.entityIds], settings);
      if (handleChange(result) === "accepted") {
        close();
      }
    } finally {
      setBusy(false);
    }
  }

  return (
    <form className="dialog-form settings-form" onSubmit={(event) => void confirm(event)}>
      {loaded === null ? null : (
        <ParameterList
          parameters={loaded.parameters}
          values={loaded.values}
          form={form}
          onEdit={(key, text) => setForm((current) => ({ ...current, [key]: text }))}
        />
      )}
      {refusal === null ? null : (
        <p className="dialog-refusal" role="alert">
          {refusal}
        </p>
      )}
      <div className="dialog-buttons">
        <button type="submit" className="btn primary" disabled={busy || settings === null}>
          OK
        </button>
        <button type="button" className="btn" onClick={close}>
          Abbrechen
        </button>
      </div>
    </form>
  );
}
