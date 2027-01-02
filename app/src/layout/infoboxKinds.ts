import type { InfoboxField, InfoboxLengthField } from "./contract";

/** The kinds of infobox field, e.g. `length`. */
export type InfoboxFieldKind = InfoboxField["kind"];

/** The infobox field of the kind `K`. */
export type InfoboxFieldOf<K extends InfoboxFieldKind> = Extract<InfoboxField, { kind: K }>;

/** What `useInfobox` needs to know of one kind of field. */
interface InfoboxKind<F extends InfoboxField> {
  /**
   * What the infobox shows of `field`, as plain data: when it changes, the field is offered
   * anew.
   */
  readonly shown: (field: F) => unknown;
  /**
   * `field` as offered to the infobox, its functions calling those of `latest()`, the field
   * with its id of the latest render (`undefined` once it is gone or of another kind).
   */
  readonly live: (field: F, latest: () => InfoboxField | undefined) => F;
}

/**
 * Everything about a kind of infobox field the layout contract handles, by kind, in one
 * place: a new kind of field (a further member of {@link InfoboxField}) is an entry here and
 * a view in `Infobox` (`FIELD_VIEWS`); the compiler asks for both.
 */
const KINDS: { readonly [K in InfoboxFieldKind]: InfoboxKind<InfoboxFieldOf<K>> } = {
  length: {
    shown: (field) => ({
      kind: field.kind,
      id: field.id,
      label: field.label,
      value: field.value,
      text: field.format.text(field.value),
      symbol: field.format.symbol,
      readOnly: field.readOnly ?? false,
      note: field.note ?? null,
      inherited: field.inherited ?? false,
      overridden: field.override !== undefined,
    }),
    live: (field, latest) => {
      const current = () => {
        const found = latest();
        return found?.kind === "length" ? found : field;
      };
      return {
        ...field,
        format: {
          symbol: field.format.symbol,
          text: (metres) => current().format.text(metres),
          parse: (text) => current().format.parse(text),
        },
        onCommit: (metres) => current().onCommit(metres),
        ...liveOverride(field, current),
      };
    },
  },
  cycle: {
    shown: (field) => ({ kind: field.kind, id: field.id, label: field.label, value: field.value }),
    live: (field, latest) => ({
      ...field,
      onNext: () => {
        const found = latest();
        return found?.kind === "cycle" ? found.onNext() : undefined;
      },
    }),
  },
  choice: {
    shown: (field) => ({
      kind: field.kind,
      id: field.id,
      label: field.label,
      value: field.value,
      options: field.options,
      readOnly: field.readOnly ?? false,
      note: field.note ?? null,
      inherited: field.inherited ?? false,
      overridden: field.override !== undefined,
    }),
    live: (field, latest) => ({
      ...field,
      onChoose: (value) => {
        const found = latest();
        return found?.kind === "choice" ? found.onChoose(value) : undefined;
      },
      ...liveOverride(field, () => {
        const found = latest();
        return found?.kind === "choice" ? found : field;
      }),
    }),
  },
  text: {
    shown: (field) => ({
      kind: field.kind,
      id: field.id,
      label: field.label,
      value: field.value,
      note: field.note ?? null,
    }),
    live: (field) => field,
  },
  links: {
    shown: (field) => ({
      kind: field.kind,
      id: field.id,
      label: field.label,
      links: field.links,
      wraps: field.wraps ?? false,
    }),
    live: (field, latest) => ({
      ...field,
      onOpen: (key) => {
        const found = latest();
        return found?.kind === "links" ? found.onOpen(key) : undefined;
      },
    }),
  },
};

/**
 * The marking of a value that overrides its type (#345) of `field`, its buttons calling those
 * of `current()`; nothing without one.
 */
function liveOverride(
  field: Pick<InfoboxLengthField, "override">,
  current: () => Pick<InfoboxLengthField, "override">,
): Pick<InfoboxLengthField, "override"> {
  return field.override === undefined
    ? {}
    : {
        override: {
          onTakeIntoType: () => current().override?.onTakeIntoType(),
          onResetToType: () => current().override?.onResetToType(),
        },
      };
}

/** The handling of the kind of `field`. */
function kindOf<F extends InfoboxField>(field: F): InfoboxKind<F> {
  return KINDS[field.kind] as unknown as InfoboxKind<F>;
}

/** What the infobox shows of `field` (see {@link InfoboxKind.shown}). */
export function shownField(field: InfoboxField): unknown {
  return kindOf(field).shown(field);
}

/** `field` with its functions calling those of `latest()` (see {@link InfoboxKind.live}). */
export function liveField(
  field: InfoboxField,
  latest: () => InfoboxField | undefined,
): InfoboxField {
  return kindOf(field).live(field, latest);
}
