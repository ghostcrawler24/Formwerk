import type { ParameterSetting } from "../../BackendClient";
import { isSlab, slabParameters } from "../SlabParameters";
import { lockErrors, wallParameters } from "../WallParameters";
import { blockedBy, changedTo, invalid, noChange, type MockChange } from "../MockProject";
import { moveToStoreys } from "./MoveToStoreys";

/** The key of the Base Storey in the parameter list of wall and slab (#324). */
export const BASE_STOREY = "baseStorey";

/**
 * „Einstellungen ändern“ of `entityIds` with a new Base Storey (#324), like the kernel: the
 * components go to the Storey as „Auf Geschoss verschieben“ moves them (the offset stays, a
 * Top Storey goes up or down by as many Storeys), then the other `settings` are written by
 * `change`. A Top Storey that cannot go along or would lie below the Base Storey, and a
 * locked Layer, are not allowed. `null` for settings without a Base Storey.
 */
export function changeWithBaseStorey(
  entityIds: string[],
  settings: ParameterSetting[],
  change: (entityIds: string[], settings: ParameterSetting[]) => MockChange,
): MockChange | null {
  const named = settings.find(({ key }) => key === BASE_STOREY);
  if (named === undefined) {
    return null;
  }
  const rest = settings.filter(({ key }) => key !== BASE_STOREY);
  return (state, numbers) => {
    const target = named.value;
    if (typeof target !== "string") {
      return invalid(`invalid change: ${BASE_STOREY} takes a Storey`);
    }
    const { project } = state;
    const index = (storeyId: unknown) => project.storeys.findIndex(({ id }) => id === storeyId);
    if (index(target) < 0) {
      return invalid(`invalid change: there is no Storey ${target}`);
    }
    const valuesOf = (id: string) =>
      isSlab(state, id) ? slabParameters(state, id) : wallParameters(state, id);
    const locked = lockErrors(
      state.attributes,
      entityIds.map((id) => [id, valuesOf(id)?.layerRef] as const),
    );
    if (locked.length > 0) {
      return blockedBy(locked);
    }

    // A Top Storey goes along as many Storeys as the Base Storey.
    const parameters = new Map(state.parameters);
    for (const id of entityIds) {
      const values = valuesOf(id);
      const top = state.parameters.get(id)?.topStorey;
      if (values === null || typeof top !== "string") {
        continue;
      }
      const along = index(top) - index(values.baseStorey) + index(target);
      if (along < 0 || along >= project.storeys.length) {
        return invalid(
          `invalid change: the Top Storey of ${id} cannot go along: the project has no storey that many Storeys away from ${target}`,
        );
      }
      parameters.set(id, { ...state.parameters.get(id), topStorey: project.storeys[along].id });
    }

    const moved = moveToStoreys(entityIds, [target], false)(state, numbers);
    if (moved.status !== "changed" && moved.status !== "unchanged") {
      return moved;
    }
    const base = moved.status === "changed" ? { ...moved.state, parameters } : state;
    const further = rest.length === 0 ? null : change(entityIds, rest)(base, numbers);
    if (further !== null && further.status !== "changed" && further.status !== "unchanged") {
      return further;
    }
    const result = further?.status === "changed" ? further.state : base;
    for (const id of entityIds) {
      const top = result.parameters.get(id)?.topStorey;
      if (typeof top === "string" && index(top) < index(target)) {
        return invalid(`invalid change: the Top Storey of ${id} would lie below its Base Storey`);
      }
    }
    return moved.status === "unchanged" && further?.status !== "changed"
      ? noChange()
      : changedTo(
          result,
          further?.status === "changed"
            ? { numbers: further.numbers, notice: further.notice }
            : {},
        );
  };
}
