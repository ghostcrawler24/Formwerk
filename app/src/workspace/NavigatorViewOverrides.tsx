import { useEffect, useRef, useState } from "react";

import type {
  ComponentEntry,
  ParameterDefinition,
  ParameterSetting,
  ProjectState,
  ProjectView,
  ProjectViewOverride,
} from "../backend/BackendClient";
import { useBackend, useLockReason } from "../backend/BackendContext";
import { SymbolButton } from "../layout/SymbolButton";
import type { ChangeHandler } from "./Changes";
import { useComponentListLoader } from "./ComponentListSource";
import { NavigatorSection } from "./NavigatorSection";
import { useOpenViewAppearance } from "./ViewAppearanceDialog";

/** The View whose overrides the section lists, or why it lists none, e.g. of 3D. */
export type OverridesOf = { readonly view: ProjectView } | { readonly none: string };

/**
 * The section *View Overrides* of the Navigator (#592): those of the View chosen, each with its
 * component and what it says, so that a hidden one is found again. A click opens „Darstellung in
 * dieser View“ for its component, the button behind it resets it, „Alle zurücksetzen“ every one
 * in one Undo Step. One that draws nothing, because its component is missing or stands on
 * another Storey, says so and can only be reset. With `readOnly`, the branch of the view shown,
 * it lists none and says why: they stand in the files of that branch.
 */
export function NavigatorViewOverrides({
  project,
  of,
  readOnly,
  handleChange,
}: {
  project: ProjectState;
  of: OverridesOf;
  readOnly: string | null;
  handleChange: ChangeHandler;
}) {
  const backend = useBackend();
  const locked = useLockReason();
  const openAppearance = useOpenViewAppearance();
  const parameters = useOverrideFields(project);
  const components = useComponents();
  const busy = useRef(false);
  const view = "view" in of ? of.view : null;
  const reason = view === null || readOnly === null ? null : `Nur lesbar: ${readOnly}`;
  const overrides =
    view === null || reason !== null
      ? []
      : (project.viewOverrides ?? []).filter(({ viewId }) => viewId === view.id);
  const none = "none" in of ? of.none : "Keine View Overrides.";

  const reset = (ids: readonly string[]) => {
    if (view === null || busy.current) {
      return;
    }
    busy.current = true;
    void backend
      .resetViewOverrides(view.id, [...ids])
      .then(handleChange)
      .finally(() => {
        busy.current = false;
      });
  };

  return (
    <NavigatorSection
      title="View Overrides"
      detail={view === null ? null : view.name || view.id}
      action={
        <SymbolButton
          icon="reset"
          name="Alle zurücksetzen"
          size={16}
          className="navigator-action"
          impossible={locked ?? reason ?? (overrides.length === 0 ? none : null)}
          onClick={() => reset(overrides.map(({ id }) => id))}
        />
      }
    >
      {overrides.length === 0 ? (
        <p className="navigator-empty">
          {reason === null ? none : `${reason}. Zum Ändern auf den Branch wechseln.`}
        </p>
      ) : (
        <ul className="navigator-list" aria-label="View Overrides">
          {overrides.map((override) => (
            <OverrideEntry
              key={override.id}
              override={override}
              summary={summaryOf(override.values, parameters)}
              idle={view === null ? null : idleReason(override, view, components)}
              locked={locked}
              onOpen={(entityId) =>
                openAppearance({ viewId: override.viewId, entityIds: [entityId] })
              }
              onReset={() => reset([override.id])}
            />
          ))}
        </ul>
      )}
    </NavigatorSection>
  );
}

/** Why an override draws nothing: in short behind its name, and in a sentence. */
interface Idle {
  readonly short: string;
  readonly reason: string;
}

/** A row: the component with `summary`, what the View says of it, and „zurücksetzen“ behind it. */
function OverrideEntry({
  override: { id, entityId },
  summary,
  idle,
  locked,
  onOpen,
  onReset,
}: {
  override: ProjectViewOverride;
  summary: string;
  idle: Idle | null;
  locked: string | null;
  onOpen: (entityId: string) => void;
  onReset: () => void;
}) {
  const name = entityId ?? id;
  return (
    <li className="navigator-override">
      <button
        type="button"
        className={idle === null ? "navigator-entry" : "navigator-entry navigator-entry--broken"}
        title={
          idle === null
            ? `${name}: ${summary} (Klick öffnet „Darstellung in dieser View“)`
            : `${name}: ${idle.reason}`
        }
        aria-disabled={idle === null ? undefined : "true"}
        onClick={idle === null && entityId !== null ? () => onOpen(entityId) : undefined}
      >
        <span className="navigator-override-text">
          <span className="navigator-entry-name">{name}</span>
          {idle === null ? null : ` (${idle.short})`}{" "}
          <span className="navigator-override-summary">{summary}</span>
        </span>
      </button>
      <SymbolButton
        icon="reset"
        name={`${name} zurücksetzen`}
        size={16}
        className="navigator-action"
        impossible={locked}
        onClick={onReset}
      />
    </li>
  );
}

/** The fields of a View Override, anew with every state of `project`: a Line Type may be renamed. */
function useOverrideFields(project: ProjectState): readonly ParameterDefinition[] {
  const backend = useBackend();
  const [parameters, setParameters] = useState<readonly ParameterDefinition[]>([]);
  // Most projects have none: nothing is asked then.
  const needed = (project.viewOverrides ?? []).length > 0;
  useEffect(() => {
    if (!needed) {
      return;
    }
    let current = true;
    void backend.viewOverrideParameters().then((result) => {
      if (current && result.status === "ok") {
        setParameters(result.data);
      }
    });
    return () => {
      current = false;
    };
  }, [backend, needed, project]);
  return parameters;
}

/** The components of the project by ID, `null` until the core listed them. */
function useComponents(): ReadonlyMap<string, ComponentEntry> | null {
  const load = useComponentListLoader();
  const [components, setComponents] = useState<ReadonlyMap<string, ComponentEntry> | null>(null);
  useEffect(() => {
    let current = true;
    void load().then((result) => {
      if (current && result.status === "ok") {
        setComponents(new Map(result.data.map((entry) => [entry.id, entry])));
      }
    });
    return () => {
      current = false;
    };
  }, [load]);
  return components;
}

/** Why `override` of `view` draws nothing; `null` while it does or `components` is not there yet. */
function idleReason(
  { entityId }: ProjectViewOverride,
  view: ProjectView,
  components: ReadonlyMap<string, ComponentEntry> | null,
): Idle | null {
  if (entityId === null) {
    return { short: "ohne Bauteil", reason: "Der View Override nennt kein Bauteil und wirkt nicht." };
  }
  if (components === null) {
    return null;
  }
  const entry = components.get(entityId);
  if (entry === undefined) {
    return {
      short: "fehlt",
      reason: "Das Bauteil fehlt im Projekt, der View Override wirkt nicht.",
    };
  }
  // A Subblock stands on the Storey of its host.
  const storeyId = entry.storeyId ?? components.get(entry.hostId ?? "")?.storeyId ?? null;
  return storeyId === null || view.storeyId === null || storeyId === view.storeyId
    ? null
    : {
        short: "anderes Geschoss",
        reason: "Das Bauteil steht auf einem anderen Geschoss, der View Override wirkt nicht.",
      };
}

/** What `values` say, e.g. „Sichtbarkeit: Ausgeblendet · Stift: 2“, in the words of `parameters`. */
function summaryOf(
  values: readonly ParameterSetting[],
  parameters: readonly ParameterDefinition[],
): string {
  return values
    .map(({ key, value }) => {
      const parameter = parameters.find((candidate) => candidate.key === key);
      const option = parameter?.options.find((candidate) => candidate.value === value);
      return `${parameter?.label ?? key}: ${option?.label ?? String(value)}`;
    })
    .join(" · ");
}
