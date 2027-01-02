import { useMemo, useState } from "react";

import { useBackend } from "../backend/BackendContext";
import { useInfobox, type InfoboxField } from "../layout/contract";
import { useAnswerEffect } from "../project/ProjectContext";
import type { ChangeHandler } from "./Changes";
import { useComponentListLoader } from "./ComponentListSource";
import { valueOf } from "./ParameterForm";
import { PART, partSettings, type PartSettings } from "./PartSettings";
import { readOnlyField, useProjectFields } from "./ReadOnlyField";
import type { Selection } from "./Selection";
import { branchPartSource, projectSource, type MeshesOfParts, type PartSource } from "./SettingsSource";
import { infoboxLengthFormat } from "./WallInfobox";
import { windowFields } from "./WindowInfobox";
import { useUnits } from "./Units";

/**
 * The fields of the infobox for the selected promoted detail of a window or door (#648), in the
 * floor plan and in 3D: with exactly one component selected and that one a `part`, which detail
 * it is, its host with „Host auswählen“, the type of the host and the fields of
 * {@link windowFields} for its own values, loaded anew once the components may have changed. They are the
 * values of the window or door: a change (`changeObjectParameters`), „In Typ übernehmen“ and „Auf
 * Typ zurücksetzen“ go to the core after `onChange` with the ID of the detail, the answer to
 * `handleChange`. A value from the type is marked and says so. Otherwise nothing, and nothing
 * while `hidden`, as {@link useWindowInfobox}.
 */
export function usePartInfobox({
  selection,
  hidden = false,
  onChange,
  handleChange,
}: {
  selection: Selection;
  hidden?: boolean;
  onChange: () => void;
  handleChange: ChangeHandler;
}): void {
  const backend = useBackend();
  const loadComponents = useComponentListLoader();
  const source = useMemo(() => projectSource(backend, loadComponents), [backend, loadComponents]);
  const fields = usePartFields(source, selection, hidden, {
    parameter: async (entityId, key, value) => {
      onChange();
      handleChange(await backend.changeObjectParameters([entityId], [{ key, value }]));
    },
    take: async (entityId, key) => {
      onChange();
      handleChange(await backend.takeIntoType({ entityId, key }));
    },
    reset: async (entityId, key) => {
      onChange();
      handleChange(await backend.resetToType({ entityId, key }));
    },
  });
  useInfobox(useProjectFields(fields));
}

/**
 * {@link usePartInfobox} of a view on the Model Branch `branch`, which shows `meshes`: the values
 * there, each read only with the note „Nur lesbar: <branch>“; „Host auswählen“ works.
 */
export function useBranchPartInfobox({
  selection,
  branch,
  meshes,
}: {
  selection: Selection;
  branch: string;
  meshes: MeshesOfParts;
}): void {
  const backend = useBackend();
  const source = useMemo(
    () => branchPartSource(backend, branch, meshes),
    [backend, branch, meshes],
  );
  const fields = usePartFields(source, selection, false, null);
  useInfobox(fields.map((field) => readOnlyField(field, `Nur lesbar: ${branch}`)));
}

/** What a field of the detail `entityId` does with its value `key`. */
interface PartActions {
  readonly parameter: (
    entityId: string,
    key: string,
    value: Parameters<Parameters<typeof windowFields>[3]>[1],
  ) => Promise<void>;
  readonly take: (entityId: string, key: string) => Promise<void>;
  readonly reset: (entityId: string, key: string) => Promise<void>;
}

/**
 * The settings of the detail `entityId` of `source`, `null` for any other component and, after
 * calling `failed`, when the core could not answer.
 */
async function loadedOf(
  source: PartSource,
  entityId: string,
  failed: () => void,
): Promise<{ entityId: string; settings: PartSettings } | null> {
  const settings = await partSettings(source, entityId);
  if (settings?.status === "error") {
    failed();
  }
  return settings?.status === "ok" ? { entityId, settings: settings.data } : null;
}

/** The fields of the one promoted detail selected, from `source`; without `actions` to look at. */
function usePartFields(
  source: PartSource,
  selection: Selection,
  hidden: boolean,
  actions: PartActions | null,
): InfoboxField[] {
  const units = useUnits();
  const format = useMemo(() => infoboxLengthFormat(units), [units]);
  const [selectedId = null] = !hidden && selection.ids.size === 1 ? selection.ids : [];
  const [loaded, setLoaded] = useState<{ entityId: string; settings: PartSettings } | null>(null);
  const failed = useAnswerEffect(["components"], () => {
    if (selectedId === null) {
      return;
    }
    let current = true;
    void loadedOf(source, selectedId, failed).then((next) => {
      if (current) {
        setLoaded(next);
      }
    });
    return () => {
      current = false;
    };
  }, [source, selectedId]);
  if (selectedId === null || loaded?.entityId !== selectedId) {
    return [];
  }
  const { parameters, values, host, attributes } = loaded.settings;
  // A field keeps what was typed until its promise settles: then the new values are there (#652).
  const parameter = async (...change: Parameters<PartActions["parameter"]>) => {
    await actions?.parameter(...change);
    const next = await loadedOf(source, selectedId, failed);
    setLoaded((shown) => (shown?.entityId === selectedId ? next : shown));
  };
  const fromType = `Aus dem Typ ${host.type ?? ""} von ${host.id}`;
  const own = windowFields(
    parameters.filter(({ key }) => key !== PART),
    values,
    format,
    (key, value) => parameter(selectedId, key, value),
    attributes,
    actions === null
      ? null
      : {
          take: (key) => actions.take(selectedId, key),
          reset: (key) => actions.reset(selectedId, key),
        },
  );
  const inherited = new Set(
    values.filter(({ origin }) => origin === "type").map(({ key }) => `window-${key}`),
  );
  const detail = parameters
    .find(({ key }) => key === PART)
    ?.options.find(({ value }) => value === valueOf(values, PART)?.value);
  return [
    { kind: "text", id: "part-detail", label: "Detail", value: detail?.label ?? "–" },
    {
      kind: "links",
      id: "part-host",
      label: `Host ${host.id}`,
      links: [{ key: host.id, text: "Host auswählen" }],
      wraps: true,
      onOpen: (hostId) => selection.select([hostId]),
    },
    ...(host.type === null
      ? []
      : [{ kind: "text", id: "part-type", label: "Typ", value: host.type } as const]),
    ...own.map((field) =>
      inherited.has(field.id) && (field.kind === "length" || field.kind === "choice")
        ? { ...field, inherited: true, note: fromType }
        : field,
    ),
  ];
}
