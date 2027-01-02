import type { CadAttributeKind, ParameterDefinition } from "../BackendClient";
import { isMockUsedWith } from "./Attributes";
import { MOCK_DOOR_PARAMETERS } from "./Doors";
import type { MockProjectState } from "./MockProject";
import { MOCK_WINDOW_PARAMETERS } from "./Openings";
import { partParameters } from "./PartDetails";
import { MOCK_SLAB_PARAMETERS } from "./SlabParameters";
import { MOCK_STAIR_PARAMETERS } from "./StairParameters";
import { MOCK_WALL_PARAMETERS } from "./WallParameters";

/** The parameters of the tools with settings. */
const TOOL_PARAMETERS: Readonly<Record<string, readonly ParameterDefinition[]>> = {
  wall: MOCK_WALL_PARAMETERS,
  slab: MOCK_SLAB_PARAMETERS,
  window: MOCK_WINDOW_PARAMETERS,
  door: MOCK_DOOR_PARAMETERS,
  stair: MOCK_STAIR_PARAMETERS,
};

/** The use a reference of `tool` to an entry of `kind` is for (#181, #320), `null` for any. */
function useOf(tool: string, kind: CadAttributeKind): string | null {
  return kind === "assembly" ? tool : kind === "hatchPattern" ? "cover" : null;
}

/**
 * The parameter list of `tool` like the core's, with the CAD Attributes and Storeys of `state` as
 * the options of the fields that reference them: only the entries for the use of the reference, a
 * Window or Door Type with its code before its name (#344). `null` for a tool without settings.
 */
export function toolParameterList(
  state: MockProjectState,
  tool: string,
): ParameterDefinition[] | null {
  // A promoted detail has those of every detail (#647).
  const list = tool === "part" ? partParameters() : TOOL_PARAMETERS[tool];
  if (list === undefined) {
    return null;
  }
  return structuredClone(list).map((parameter) => {
    if (parameter.kind === "storey") {
      const { storeys } = state.project;
      return { ...parameter, options: storeys.map(({ id, name }) => ({ value: id, label: name })) };
    }
    const kind = parameter.attributeKind;
    if (kind === null) {
      return parameter;
    }
    const use = useOf(tool, kind);
    return {
      ...parameter,
      options: state.attributes[kind]
        .filter((entry) => use === null || isMockUsedWith(entry, use))
        .map(({ id, values }) => ({
          value: id,
          label: `${String(values.code ?? "")} ${String(values.name ?? "")}`.trim(),
        })),
    };
  });
}
