import type { OpeningFlip, ParameterSetting } from "../../BackendClient";
import { mirroringSettings, otherSide, withoutRepeatedTypeValues } from "../MirroredOpenings";
import { invalid, noChange, changedTo, type MockChange } from "../MockProject";
import { changeOpenings, findOpening } from "../OpeningSettings";
import { typeValues } from "../OpeningTypes";

/**
 * „Links/rechts spiegeln“ and „Aufschlag wechseln“ (#342) like the core: a door swaps its
 * hinge side or its swing side, a window mirrors its division with the hinge of every field;
 * it is „Einstellungen ändern“ of each opening, under a title of its own. No ID, an ID that is
 * no window or door and the swing of a window are the kernel's errors; a window with nothing to
 * mirror is no change. A change the settings do not allow (a locked Layer) blocks as there.
 */
export function flipOpenings({ entityIds, flip }: OpeningFlip): MockChange {
  return (state, numbers) => {
    if (entityIds.length === 0) {
      return invalid("invalid change: at least one opening must be flipped");
    }
    let current = state;
    let changed = false;
    for (const entityId of entityIds) {
      const found = findOpening(state, entityId);
      if (found === null) {
        return invalid(`invalid change: ${entityId} is no window or door of the project`);
      }
      if (found.opening.kind === "window" && flip === "swing") {
        return invalid(`invalid change: ${entityId} is a window, which has no swing to change`);
      }
    }
    for (const entityId of entityIds) {
      const { opening } = findOpening(current, entityId)!;
      const own = current.parameters.get(entityId);
      const settings: ParameterSetting[] =
        flip === "swing"
          ? [{ key: "swingSide", value: otherSide(opening.swingSide) }]
          : mirroringSettings(opening, {
              ...typeValues(current.attributes, opening.kind, own?.typeRef),
              ...own,
            });
      if (settings.length === 0) {
        continue;
      }
      const outcome = changeOpenings([entityId], settings)(current, numbers);
      if (outcome.status === "changed") {
        const parameters = new Map(outcome.state.parameters);
        const keys = settings.map(({ key }) => key);
        parameters.set(
          entityId,
          withoutRepeatedTypeValues(current, opening.kind, parameters.get(entityId) ?? {}, keys),
        );
        current = { ...outcome.state, parameters };
        changed = true;
      } else if (outcome.status !== "unchanged") {
        return outcome;
      }
    }
    return changed ? changedTo(current) : noChange();
  };
}
