import { useEffect, useState, type FormEvent } from "react";

import type { ProjectSettings, ProjectState } from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import { useAction, useDialog, useLayoutContract } from "../layout/contract";
import { changeHandler } from "./Changes";
import { changedSettings, initialForm, type ParameterForm } from "./ParameterForm";
import { ParameterList } from "./ParameterList";
import { HeldUnits, useUnits } from "./Units";

/** The id of the dialog „Projekt-Einstellungen“ with the layout contract, and of its action. */
export const PROJECT_SETTINGS_DIALOG = "project-settings";

/**
 * Offers „Projekt-Einstellungen“ as an action of the menu „Projekt“ while the calling
 * component is mounted, and registers its dialog as {@link PROJECT_SETTINGS_DIALOG}, which
 * hands the new project state to `onChanged`: the action opens it.
 */
export function useProjectSettingsAction(onChanged: (state: ProjectState) => void): void {
  const contract = useLayoutContract();
  useDialog({
    id: PROJECT_SETTINGS_DIALOG,
    title: "Projekt-Einstellungen",
    component: (
      <HeldUnits>
        <ProjectSettingsDialog onChanged={onChanged} />
      </HeldUnits>
    ),
  });
  useAction({
    id: PROJECT_SETTINGS_DIALOG,
    changesProject: true,
    label: "Projekt-Einstellungen",
    menu: "project",
    title: "Projektinfo, Einheiten und Bezugshöhe des Projekts",
    run: () => contract.openDialog(PROJECT_SETTINGS_DIALOG),
  });
}

/**
 * The dialog „Projekt-Einstellungen“, registered as {@link PROJECT_SETTINGS_DIALOG}: it loads
 * the Project Settings (project name, project info, units, reference elevation) from the
 * backend and shows them with the building block „Parameterliste“. Everything stays in the
 * dialog until OK; while a field holds no valid value, OK is greyed out.
 *
 * OK sends only the fields that were changed, as one `changeProjectSettings`, the Undo Step
 * „Projekt-Einstellungen ändern“; without a change it only closes the dialog. Accepted, the
 * dialog closes and the new project state goes to `onChanged`, so lengths everywhere follow
 * new units; blocked or an error, it stays open and shows the core's message. „Abbrechen“
 * and Escape close it without a change. It is mounted only while it is open, so it loads
 * anew every time.
 */
export function ProjectSettingsDialog({
  onChanged,
}: {
  onChanged: (state: ProjectState) => void;
}) {
  const backend = useBackend();
  const contract = useLayoutContract();
  const units = useUnits();
  const [loaded, setLoaded] = useState<ProjectSettings | null>(null);
  const [form, setForm] = useState<ParameterForm>({});
  // Why the core did not change the settings, until the next try.
  const [refusal, setRefusal] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const close = () => contract.closeDialog(PROJECT_SETTINGS_DIALOG);

  useEffect(() => {
    let current = true;
    void backend.projectSettings().then((settings) => {
      if (!current) {
        return;
      }
      if (settings.status === "error") {
        setRefusal(settings.error.message);
      } else {
        setLoaded(settings.data);
        setForm(initialForm(settings.data.parameters, settings.data.values, units));
      }
    });
    return () => {
      current = false;
    };
  }, [backend, units]);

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
      if (handleChange(await backend.changeProjectSettings(settings)) === "accepted") {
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
