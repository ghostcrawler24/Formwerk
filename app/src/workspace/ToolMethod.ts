import type { ActionIcon, InfoboxField } from "../layout/contract";

/** A method of a tool as the field „Methode“ offers it: its value, name and symbol. */
export interface MethodOption<T extends string = string> {
  readonly value: T;
  readonly label: string;
  readonly icon: ActionIcon;
}

/**
 * The methods of a tool (see `ToolInstance.method`), from which the infobox makes its one
 * field „Methode“ (see {@link methodField}).
 */
export interface ToolMethod {
  /** The methods, in the order of the field. */
  readonly options: readonly MethodOption[];
  /** The value of the one chosen. */
  readonly chosen: string;
  /** Chooses the method `value`, for the session, not for the project. */
  readonly choose: (value: string) => void;
}

/** The methods `options` of a tool, `chosen` chosen; a new one goes to `onChoose`. */
export function toolMethod<T extends string>(
  options: readonly MethodOption<T>[],
  chosen: T,
  onChoose: (method: T) => void,
): ToolMethod {
  return {
    options,
    chosen,
    choose: (value) => {
      const option = options.find((candidate) => candidate.value === value);
      if (option !== undefined) {
        onChoose(option.value);
      }
    },
  };
}

/** The field „Methode“ of the infobox: a symbol button per method, the chosen one pressed. */
export function methodField({ options, chosen, choose }: ToolMethod): InfoboxField {
  return {
    kind: "choice",
    id: "method",
    label: "Methode",
    value: chosen,
    options: options.map(({ value, label, icon }) => ({ value, label, icon })),
    onChoose: choose,
  };
}
