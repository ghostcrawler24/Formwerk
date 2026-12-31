import type { MoveIntoBlock, ParameterValue, ProjectDiagnostic } from "../../BackendClient";
import {
  blockedBy,
  changedTo,
  invalid,
  noChange,
  type MockChange,
  type MockProjectState,
} from "../MockProject";
import { findOpening, openingParameters } from "../OpeningSettings";
import { findPart } from "../PartDetails";
import { slabParameters } from "../SlabParameters";
import { findStair } from "../Stairs";
import {
  blockOf,
  hostsAbove,
  objectRecordPath,
  undrawnAmong,
  type MockListedComponent,
} from "../Undrawn";
import { wallParameters } from "../WallParameters";

/** What the kernel calls the kinds that may be a Block as well as a Subblock, by `objectType`. */
const NAMES: Readonly<Record<string, string>> = {
  freeform: "Die Freiform",
  genericObject: "Das Bauteil",
};

/**
 * „In Block aufnehmen“ (`hostRef` names the host) and „Aus Block lösen“ (`null`) like the core
 * (#642): the Freiformen and Objekte `entityIds` of the Bauteil-Liste sit in the host from now
 * on, without a Storey of their own, or stand alone on the Storey of their topmost Block; one
 * that sits in another of them goes along with it. What it cannot take, a host that is the
 * component itself or sits in it, and a locked Layer of a component or the host are refused in
 * the kernel's wording. The files follow from the hosts (see {@link objectRecordPath}).
 */
export function moveIntoBlock({ entityIds, hostRef }: MoveIntoBlock): MockChange {
  return (state) => {
    if (entityIds.length === 0) {
      return invalid("invalid change: no component given to take into a Block or out of it");
    }
    const listed = new Map(undrawnAmong(state.components).map((entry) => [entry.id, entry]));
    const chosen: MockListedComponent[] = [];
    for (const id of new Set(entityIds)) {
      const entry = listed.get(id);
      if (entry === undefined || NAMES[entry.objectType] === undefined) {
        return invalid(`invalid change: ${id} is no freeform or genericObject of the project`);
      }
      chosen.push(entry);
    }
    const refused = ({ id, objectType }: MockListedComponent, what: string) =>
      invalid(`${NAMES[objectType]} ${id} lässt sich nicht ${what}`);

    const host = hostRef === null ? null : findHost(state, hostRef);
    if (host === undefined) {
      return invalid(`invalid change: host ${hostRef} is no 3D Object of the project`);
    }
    if (hostRef !== null) {
      const above = hostsAbove(state, hostRef);
      for (const entry of chosen) {
        if (entry.id === hostRef) {
          return refused(entry, "in sich selbst aufnehmen.");
        }
        if (above.includes(entry.id)) {
          return refused(entry, `in ${hostRef} aufnehmen: ${hostRef} sitzt selbst in ${entry.id}.`);
        }
      }
    } else {
      const alone = chosen.find((entry) => entry.hostId == null);
      if (alone !== undefined) {
        return invalid(`invalid change: ${alone.id} sits in no component`);
      }
    }

    const outermost = chosen.filter(
      ({ id }) => !hostsAbove(state, id).some((above) => entityIds.includes(above)),
    );
    const moved = new Map<string, MockListedComponent>();
    for (const entry of outermost) {
      if (hostRef !== null) {
        if (entry.hostId !== hostRef) {
          moved.set(entry.id, { ...entry, storeyId: null, hostId: hostRef });
        }
        continue;
      }
      const { storeyId } = blockOf(state, entry.id);
      if (storeyId === null) {
        return refused(
          entry,
          "herauslösen: Der oberste Block fehlt, und mit ihm das Geschoss. In ein anderes " +
            "Bauteil aufnehmen geht trotzdem.",
        );
      }
      moved.set(entry.id, { ...entry, storeyId, hostId: null });
    }
    if (moved.size === 0) {
      return noChange();
    }

    const after: MockProjectState = {
      ...state,
      components: state.components?.map((entry) => moved.get(entry.id) ?? entry),
    };
    // Like the kernel: the components that move, with all that sits in them, then the host.
    const moving = undrawnAmong(state.components).filter(
      ({ id }) => moved.has(id) || hostsAbove(state, id).some((above) => moved.has(above)),
    );
    const locked =
      moving
        .map(({ id, objectType, layerRef }) =>
          lockError(after, id, NAMES[objectType] ?? "Das Bauteil", layerRef),
        )
        .find((error) => error !== null) ??
      (host === null || hostRef === null
        ? null
        : lockError(state, hostRef, host.name, host.layerRef));
    return locked === null ? changedTo(after) : blockedBy([locked], after);
  };
}

/** A component as a host: what the kernel calls it, and its Layer, if known. */
interface Host {
  readonly name: string;
  readonly layerRef: ParameterValue | null | undefined;
}

/** The component `id` of `state`, drawn or only listed, as a {@link Host}. */
function findHost(state: MockProjectState, id: string): Host | undefined {
  for (const { walls, slabs } of state.project.scenes) {
    if (walls.some(({ entityId }) => entityId === id)) {
      return { name: "Die Wand", layerRef: wallParameters(state, id)?.layerRef };
    }
    if ((slabs ?? []).some(({ entityId }) => entityId === id)) {
      return { name: "Die Decke", layerRef: slabParameters(state, id)?.layerRef };
    }
  }
  const opening = findOpening(state, id)?.opening;
  if (opening !== undefined) {
    const name = opening.kind === "door" ? "Die Tür" : "Das Fenster";
    return { name, layerRef: openingParameters(state, id)?.layerRef };
  }
  const stair = findStair(state, id);
  if (stair !== undefined) {
    return { name: "Die Treppe", layerRef: stair.values.layerRef };
  }
  const part = findPart(state, id);
  if (part !== null) {
    // A promoted detail (#647) is on the Layer of its opening.
    return { name: "Das Detail", layerRef: openingParameters(state, part.hostId)?.layerRef };
  }
  const entry = undrawnAmong(state.components).find((listed) => listed.id === id);
  return entry === undefined
    ? undefined
    : {
        name: NAMES[entry.objectType] ?? "Das Bauteil",
        layerRef: entry.layerRef,
      };
}

/** Gesperrter Layer (#171): the kernel's error about `name` `id` if `layerRef` is locked. */
function lockError(
  state: MockProjectState,
  id: string,
  name: string,
  layerRef: ParameterValue | null | undefined,
): ProjectDiagnostic | null {
  const layer = state.attributes.layer.find(
    (entry) => entry.id === layerRef && entry.values.locked === true,
  );
  return layer === undefined
    ? null
    : {
        severity: "error",
        entityId: id,
        recordPath: objectRecordPath(state, id),
        message: `${name} ${id} liegt auf dem gesperrten Layer „${String(layer.values.name ?? "")}“`,
      };
}
