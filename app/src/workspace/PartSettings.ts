import type {
  CadAttributeList,
  ErrorMessage,
  ObjectParameter,
  ParameterDefinition,
  Result,
} from "../backend/BackendClient";
import { valueOf } from "./ParameterForm";
import type { PartSource } from "./SettingsSource";

/** The Component Kind of a promoted detail of a window or door (`part`, ADR 0022). */
export const PART = "part";

/** The window or door a promoted detail sits in, and the type it has its values from. */
export interface PartHost {
  readonly id: string;
  /** The type of the host as the lists name it, e.g. „F01 Holz-Metall“; `null` without one. */
  readonly type: string | null;
}

/** Parameters with the values of components, as a form needs them. */
export interface Fields {
  readonly parameters: readonly ParameterDefinition[];
  readonly values: readonly ObjectParameter[];
}

/** The settings of one promoted detail (#648). */
export interface PartSettings extends Fields {
  readonly host: PartHost;
  /** The CAD Attributes, for the previews of its choices. */
  readonly attributes: readonly CadAttributeList[];
}

/**
 * The settings of the component `entityId` of `source`; `null` if it is no promoted detail. What the
 * source cannot say, e.g. the kind or the host, is an error.
 */
export async function partSettings(
  source: PartSource,
  entityId: string,
): Promise<Result<PartSettings, ErrorMessage> | null> {
  const kinds = await source.kinds([entityId]);
  if (kinds.status === "error") {
    return kinds;
  }
  if (kinds.data[0] !== PART) {
    return null;
  }
  const [fields, host, attributes] = await Promise.all([
    partFields(source, [entityId], []),
    partHost(source, entityId),
    source.attributes(),
  ]);
  if (fields.status === "error") {
    return fields;
  }
  if (host.status === "error") {
    return host;
  }
  const lists = attributes.status === "ok" ? attributes.data : [];
  return { status: "ok", data: { ...fields.data, host: host.data, attributes: lists } };
}

/** The host of the promoted detail `entityId` of `source`, or why it cannot be read. */
export async function partHost(
  source: PartSource,
  entityId: string,
): Promise<Result<PartHost, ErrorMessage>> {
  const id = await source.hostOf(entityId);
  if (id === null) {
    return {
      status: "error",
      error: { message: `Der Host von ${entityId} lässt sich nicht lesen.` },
    };
  }
  const [values, attributes] = await Promise.all([source.values([id]), source.attributes()]);
  if (values.status === "error") {
    return values;
  }
  const typeRef = valueOf(values.data, "typeRef")?.value;
  const entry =
    attributes.status === "ok" && typeof typeRef === "string"
      ? attributes.data
          .filter(({ kind }) => kind === "windowType" || kind === "doorType")
          .flatMap(({ entries }) => entries)
          .find((candidate) => candidate.id === typeRef)
      : undefined;
  const code = entry?.values.find(({ key }) => key === "code")?.value;
  const type =
    entry === undefined ? null : `${typeof code === "string" ? code : ""} ${entry.name}`.trim();
  return { status: "ok", data: { id, type } };
}

/**
 * The fields of the promoted details `partIds` of `source`, of the parameter list of every detail
 * only those they all have: of details of one name its own, with the conditions of the window or
 * door, of different ones what every detail has (the description). Selected with components
 * of other kinds, whose parameter lists are `others`, only the fields those have as well, with the
 * values of `entityIds`, all of them.
 */
export async function partFields(
  source: PartSource,
  partIds: readonly string[],
  others: readonly (readonly ParameterDefinition[])[],
  entityIds: readonly string[] = partIds,
): Promise<Result<Fields, ErrorMessage>> {
  const [parameters, own, values] = await Promise.all([
    source.parameterList(PART),
    source.values(partIds),
    others.length === 0 ? null : source.values(entityIds),
  ]);
  if (parameters.status === "error") {
    return parameters;
  }
  if (own.status === "error") {
    return own;
  }
  if (values?.status === "error") {
    return values;
  }
  const sameDetail = valueOf(own.data, PART)?.varied !== true;
  const shown = parameters.data.filter(
    ({ key, condition }) =>
      valueOf(own.data, key) !== undefined &&
      (sameDetail || condition === null) &&
      others.every((list) => list.some((parameter) => parameter.key === key)),
  );
  return {
    status: "ok",
    data: {
      // A condition on a value that is not shown, e.g. which detail it is, holds for all of them.
      parameters: shown.map((parameter) =>
        parameter.condition === null || shown.some(({ key }) => key === parameter.condition?.key)
          ? parameter
          : { ...parameter, condition: null },
      ),
      values: values?.data ?? own.data,
    },
  };
}
