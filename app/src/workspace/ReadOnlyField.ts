import type { InfoboxField } from "../layout/contract";

/**
 * `field` only to look at, with `note` as why; a choice without previews and symbols, a value
 * without „In Typ übernehmen“ and „Auf Typ zurücksetzen“.
 */
export function readOnlyField(field: InfoboxField, note: string): InfoboxField {
  switch (field.kind) {
    case "length":
      return { ...field, readOnly: true, note, override: undefined };
    case "cycle":
      return { ...field, readOnly: true };
    case "choice":
      return {
        ...field,
        readOnly: true,
        note,
        override: undefined,
        options: field.options.map(({ value, label }) => ({ value, label })),
      };
    case "links":
    case "text":
      // Links and texts change nothing.
      return field;
  }
}
