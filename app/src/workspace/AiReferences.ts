import { useEffect, useState } from "react";

import type {
  ComponentEntry,
  ParameterDefinition,
  ProjectState,
  ProjectStorey,
} from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import { componentLabel } from "./ComponentOrder";

/**
 * A reference in a text for the AI (#228): `#storey-ground`, `#wall-001` or
 * `#wall-001.height`. The core reads the same notation from the text of an order, so what
 * the chat marks is what the AI gets as details.
 */
export interface Reference {
  /** The ID of the Storey or the component. */
  readonly id: string;
  /** The key of the parameter after the dot (parts like `sideSurfaces.left` included). */
  readonly key: string | null;
  /** The reference as written, with the `#`. */
  readonly text: string;
  /** Where it starts in the text. */
  readonly start: number;
}

/**
 * A `#` that no letter or digit precedes, the ID (letters, digits, `-`, `_` and the `~` of a
 * Branch ID like `wall~DV-7f3k9q`, #456; not ending in `-` or `~`) and the key of a
 * parameter: a dot and a letter go on, so the full stop of a sentence is no part of it.
 */
const REFERENCE =
  /(?<![\p{L}\p{N}])#([\p{L}\p{N}](?:[\p{L}\p{N}_~-]*[\p{L}\p{N}_])?)((?:\.\p{L}[\p{L}\p{N}_]*)*)/gu;

/** The references in `text` in the order they stand, a repeated one each time. */
export function parseReferences(text: string): Reference[] {
  return [...text.matchAll(REFERENCE)].map((match) => ({
    id: match[1],
    key: match[2] === "" ? null : match[2].slice(1),
    text: match[0],
    start: match.index,
  }));
}

/** A piece of a text: plain, or one of its references. */
export type TextPiece =
  | { readonly kind: "text"; readonly text: string }
  | { readonly kind: "reference"; readonly reference: Reference };

/** `text` cut into plain pieces and its references, which together give `text` again. */
export function splitReferences(text: string): TextPiece[] {
  const pieces: TextPiece[] = [];
  let at = 0;
  for (const reference of parseReferences(text)) {
    if (reference.start > at) {
      pieces.push({ kind: "text", text: text.slice(at, reference.start) });
    }
    pieces.push({ kind: "reference", reference });
    at = reference.start + reference.text.length;
  }
  if (at < text.length) {
    pieces.push({ kind: "text", text: text.slice(at) });
  }
  return pieces;
}

/** What references can name in the open project. */
export interface ReferenceIndex {
  readonly storeys: readonly ProjectStorey[];
  readonly components: readonly ComponentEntry[];
  /**
   * The parameter list by type of the components (only walls have one); `null` while it is
   * loading, when no key can be called unknown yet.
   */
  readonly parameters: ReadonlyMap<string, readonly ParameterDefinition[]> | null;
}

/** Whether the project has what `reference` names: the Storey or component, its parameter. */
export function isKnownReference(reference: Reference, index: ReferenceIndex): boolean {
  if (index.storeys.some((storey) => storey.id === reference.id)) {
    return reference.key === null;
  }
  const component = index.components.find((entry) => entry.id === reference.id);
  if (component === undefined) {
    return false;
  }
  if (reference.key === null || index.parameters === null) {
    return true;
  }
  const key = reference.key;
  return (index.parameters.get(component.objectType) ?? []).some(
    (parameter) => parameter.key === key,
  );
}

/** The entity a click on `reference` selects: a component or the one of its parameter. */
export function selectableId(reference: Reference, index: ReferenceIndex): string | null {
  return index.components.some((entry) => entry.id === reference.id) ? reference.id : null;
}

/** One entry of the list after `@`. */
export interface Suggestion {
  /** What it puts into the text, e.g. `#wall-001.height`. */
  readonly token: string;
  /** What it is, for the line under the token: the type, name or label. */
  readonly detail: string;
}

/** Most suggestions the list shows. */
export const MAX_SUGGESTIONS = 30;

/**
 * The suggestions for what stands after `@`: Storeys, then components, then parameters of
 * the components that have a list; those whose `#token`, name or label contains `query`
 * (case ignored). Without a query no parameters, since every component has dozens.
 */
export function suggestReferences(query: string, index: ReferenceIndex): Suggestion[] {
  const wanted = query.toLowerCase();
  const matches = (...texts: (string | null | undefined)[]) =>
    texts.some((text) => text?.toLowerCase().includes(wanted));
  const suggestions: Suggestion[] = [];
  for (const storey of index.storeys) {
    if (matches(`#${storey.id}`, storey.name)) {
      suggestions.push({ token: `#${storey.id}`, detail: `Storey · ${storey.name}` });
    }
  }
  for (const entry of index.components) {
    if (matches(`#${entry.id}`, entry.name)) {
      const name = entry.name ?? null;
      suggestions.push({
        token: `#${entry.id}`,
        detail: name === null ? entry.objectType : `${entry.objectType} · ${name}`,
      });
    }
  }
  if (wanted !== "") {
    for (const entry of index.components) {
      for (const parameter of index.parameters?.get(entry.objectType) ?? []) {
        const token = `#${entry.id}.${parameter.key}`;
        if (matches(token, parameter.label)) {
          suggestions.push({
            token,
            detail: `Parameter · ${parameter.label} von ${componentLabel(entry)}`,
          });
        }
      }
    }
  }
  return suggestions.slice(0, MAX_SUGGESTIONS);
}

/**
 * What the references of the open project can name, loaded anew whenever `project` is a new
 * state (after every change): its Storeys, the components of the core's list and the
 * parameter lists of their types.
 */
export function useReferenceIndex(project: ProjectState): ReferenceIndex {
  const backend = useBackend();
  const [loaded, setLoaded] = useState<Pick<ReferenceIndex, "components" | "parameters">>({
    components: [],
    parameters: null,
  });
  useEffect(() => {
    let current = true;
    void (async () => {
      const result = await backend.componentList();
      const components = result.status === "ok" ? result.data : [];
      const parameters = new Map<string, readonly ParameterDefinition[]>();
      for (const type of new Set(components.map((entry) => entry.objectType))) {
        // A type without a parameter list is an error of the core: it has none.
        const list = await backend.parameterList(type);
        parameters.set(type, list.status === "ok" ? list.data : []);
      }
      if (current) {
        setLoaded({ components, parameters });
      }
    })();
    return () => {
      current = false;
    };
  }, [backend, project]);
  return { storeys: project.storeys, ...loaded };
}
