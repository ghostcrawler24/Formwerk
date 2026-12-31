/*
 * Geförderte Details im Merge of the mock (#647, ADR 0022), like `merge/details.rs` of the
 * kernel: the values of a detail are in the record of the opening on one side and in a `part` on
 * the other once one of them promoted it. The merge compares them at one place, so none is lost
 * and none stands twice:
 *
 * - {@link onePartEach} gives a detail both sides promoted one ID before the states compare.
 * - For a step the field of each detail a side has promoted leaves the opening on every side, and
 *   the detail is an entry of its own, that of the `part`.
 * - From the records after the answers each detail goes back to one place.
 *
 * The place of the values among the parameters (`hostPosition`) the mock does not keep.
 */

import type { JsonValue, MergeEntry, ParameterChange, ParameterConflict } from "../bindings";
import { idForm } from "./Ids";
import {
  merged3,
  renamedState,
  same,
  type MockMergeSides,
  type Origin,
  type Records,
  type ResultRecord,
} from "./Merge";
import { highestNumber, numberedId, type MockProjectState } from "./MockProject";
import {
  detailNamed,
  isSwitched,
  MOCK_OPENING_DETAILS,
  partsOf,
  type MockOpeningDetail,
} from "./PartDetails";
import { mockRecords, parameterChanges, partRecord, sameJson } from "./WorkingChanges";

type Json = { [key: string]: JsonValue };

/** Makes the common state differ from any `part`, like `NOT_PROMOTED` of the kernel. */
const NOT_PROMOTED = "notPromoted";

/** One detail of one opening, with the ID its `part` has on every side that has it. */
interface Slot {
  readonly host: string;
  readonly detail: MockOpeningDetail;
  readonly part: string;
}

/** A detail as a side has it: where, and as the `part` it is or would be. */
interface Held {
  /** `nowhere`: the opening has not got the detail, a sill that is off. */
  readonly at: "nowhere" | "host" | "part";
  readonly part: ResultRecord | undefined;
  /** What the opening has at the field. */
  readonly field: JsonValue | undefined;
}

/** The record-like value of `record`, merged or as its side has it. */
export function jsonOf(record: ResultRecord): Json {
  return (record.merged ?? record.record.record) as Json;
}

function withJson(record: ResultRecord, json: Json): ResultRecord {
  return { ...record, record: { ...record.record, record: json }, merged: json };
}

function parametersOf(json: Json): Json {
  return (json.parameters ?? {}) as Json;
}

/** The values of `detail` in its `part` `json`. */
function valuesIn(detail: MockOpeningDetail, json: Json): Json {
  return (parametersOf(json)[detail.field] ?? {}) as Json;
}

/** The kind of opening `record` is, as the names of the records say it. */
export function openingKind(record: ResultRecord | undefined): "window" | "door" | null {
  const name = record?.record.name;
  return name === "Fenster" ? "window" : name === "Tür" ? "door" : null;
}

/** The detail the record `part` was promoted from, with the ID of its opening in `records`. */
export function slotOf(
  records: ReadonlyMap<string, ResultRecord>,
  part: ResultRecord,
): { host: string; detail: MockOpeningDetail } | null {
  const { name, hostId, record } = part.record;
  if (name !== "Detail" || hostId === null || record === null) {
    return null;
  }
  const detail = detailNamed(parametersOf(jsonOf(part)).part as string | undefined);
  return detail !== undefined && openingKind(records.get(hostId)) === detail.host
    ? { host: hostId, detail }
    : null;
}

function typeRefOf(json: Json): string | null {
  return ((json.references as Json | undefined)?.typeRef as string | undefined) ?? null;
}

/** `records` without the field of the detail of `slot` in its opening. */
function strip(records: Records, slot: Slot): void {
  const host = records.get(slot.host);
  if (host !== undefined && slot.detail.field in parametersOf(jsonOf(host))) {
    const json = jsonOf(host);
    const { [slot.detail.field]: _gone, ...parameters } = parametersOf(json);
    records.set(slot.host, withJson(host, { ...json, parameters }));
  }
}

/** `records` with the detail of `slot` out of its opening and `part` as its `part`. */
function setApart(records: Records, slot: Slot, part: ResultRecord | undefined): void {
  strip(records, slot);
  if (part === undefined) {
    records.delete(slot.part);
  } else {
    records.set(slot.part, part);
  }
}

/** Writes `field` at the detail of `slot` into its opening, if it is there. */
function putIntoHost(records: Records, slot: Slot, field: JsonValue | undefined): void {
  const host = records.get(slot.host);
  if (host !== undefined && field !== undefined) {
    const json = jsonOf(host);
    const parameters = { ...parametersOf(json), [slot.detail.field]: field };
    records.set(slot.host, withJson(host, { ...json, parameters }));
  }
}

/** What „Detail zurücknehmen“ of the `part` `json` leaves at the field of its opening. */
function takenBack(detail: MockOpeningDetail, json: Json): JsonValue | undefined {
  const values = valuesIn(detail, json);
  return Object.keys(values).length > 0 || isSwitched(detail) ? values : undefined;
}

/** The field of the opening with the values of `held`. */
function inHost(detail: MockOpeningDetail, held: Held): JsonValue | undefined {
  return held.at === "part" ? takenBack(detail, jsonOf(held.part!)) : held.field;
}

/** The values of a detail that changed from `old` to `now`, wherever each stands. */
function changes(old: Held | undefined, now: Held): ParameterChange[] {
  return old?.part === undefined || now.part === undefined
    ? []
    : parameterChanges(jsonOf(old.part), jsonOf(now.part));
}

/** The details of openings that one of the three states of a merge has promoted. */
export class MergeDetails {
  readonly #slots: Slot[] = [];
  /** The types that give their openings a detail that can be switched off, `<ID> <field>`. */
  readonly #types = new Set<string>();

  /** Those of `sides`, whose 3D Objects are `records`. */
  constructor(sides: MockMergeSides, records: Record<Origin, Records>) {
    // The target before the others, should an invalid state have a detail twice.
    for (const origin of ["target", "incoming", "base"] as const) {
      for (const [part, record] of records[origin]) {
        const slot = slotOf(records[origin], record);
        if (
          slot !== null &&
          !this.#slots.some(({ host, detail }) => host === slot.host && detail === slot.detail)
        ) {
          this.#slots.push({ ...slot, part });
        }
      }
    }
    for (const { attributes } of Object.values(sides) as MockProjectState[]) {
      for (const { id, values } of attributes.windowType) {
        for (const { field } of MOCK_OPENING_DETAILS.filter(isSwitched)) {
          if (values[field] === true) {
            this.#types.add(`${id} ${field}`);
          }
        }
      }
    }
  }

  /** The detail `slot` as the side `records` has it; `undefined` without its opening. */
  #held(slot: Slot, records: Records): Held | undefined {
    const { detail } = slot;
    const host = records.get(slot.host);
    if (host === undefined || openingKind(host) !== detail.host) {
      return undefined;
    }
    const part = records.get(slot.part);
    const known = part === undefined ? null : slotOf(records, part);
    if (known !== null && known.host === slot.host && known.detail === detail) {
      return { at: "part", part, field: undefined };
    }
    const json = jsonOf(host);
    const field = parametersOf(json)[detail.field];
    const there =
      !isSwitched(detail) ||
      (field === undefined
        ? this.#types.has(`${typeRefOf(json)} ${detail.field}`)
        : field !== null);
    if (!there) {
      return { at: "nowhere", part: undefined, field };
    }
    const folder = host.record.recordPath.replace(/[^/]*$/, "");
    const record: ResultRecord = {
      origin: host.origin,
      record: {
        entityKind: "object3d",
        name: "Detail",
        hostId: slot.host,
        recordPath: `${folder}${slot.part}.json`,
        record: partRecord(slot.host, detail, (field ?? {}) as Json),
        text: "",
      },
    };
    return { at: "host", part: record, field };
  }

  /** The common state `base` and the `target` with the details apart, for step 1. */
  step1(base: Records, target: Records): DetailsOfStep1 {
    const apart = { base: new Map(base), target: new Map(target) };
    const cases: [Slot, Held, Held][] = [];
    for (const slot of this.#slots) {
      const old = this.#held(slot, base);
      const now = this.#held(slot, target);
      if (old === undefined || now === undefined || (old.at !== "part" && now.at !== "part")) {
        continue;
      }
      setApart(apart.base, slot, old.at === "part" ? old.part : undefined);
      setApart(apart.target, slot, now.at === "part" ? now.part : undefined);
      cases.push([slot, old, now]);
    }
    return {
      ...apart,
      describe: (entries) => {
        for (const [slot, old, now] of cases) {
          describe(entries, slot, (entry) => ({ ...entry, parameters: changes(old, now) }));
        }
      },
      joined: (records) => {
        for (const [slot, old, now] of cases) {
          if (!records.has(slot.part)) {
            putIntoHost(records, slot, inHost(slot.detail, now.at === "part" ? old : now));
          }
        }
        return this.#asOnASide(records, [target, base]);
      },
    };
  }

  /** The three states with the details apart, for step 2; `target` is that after step 1. */
  step2(base: Records, target: Records, incoming: Records): DetailsOfStep2 {
    const apart = { base: new Map(base), target: new Map(target), incoming: new Map(incoming) };
    const cases: { slot: Slot; old: Held | undefined; now: Held; theirs: Held }[] = [];
    for (const slot of this.#slots) {
      const now = this.#held(slot, target);
      const theirs = this.#held(slot, incoming);
      // Without its opening on both sides the detail goes with that.
      if (now === undefined || theirs === undefined) {
        continue;
      }
      const old = this.#held(slot, base);
      const wasPromoted = old?.at === "part";
      if (now.at !== "part" && theirs.at !== "part") {
        // Both took it back: an opening like any other.
        if (wasPromoted) {
          setApart(apart.base, slot, undefined);
          putIntoHost(apart.base, slot, inHost(slot.detail, old));
        }
        continue;
      }
      let oldPart = old?.part;
      if (oldPart !== undefined && !wasPromoted) {
        if (now.at === "nowhere" || theirs.at === "nowhere") {
          // Promoted on one side and switched off on the other is a question.
          oldPart = withJson(oldPart, { ...jsonOf(oldPart), [NOT_PROMOTED]: true });
        } else if (now.at !== "part") {
          // The incoming branch promoted it: a new `part`.
          oldPart = undefined;
        }
      }
      setApart(apart.base, slot, oldPart);
      setApart(apart.target, slot, now.at === "part" ? now.part : undefined);
      // The target promoted it: what the incoming branch changed in the opening is a change of
      // the `part`. If it was promoted before, the incoming branch took it back.
      setApart(apart.incoming, slot, theirs.at === "part" || !wasPromoted ? theirs.part : undefined);
      cases.push({ slot, old, now, theirs });
    }
    const jsonIn = (held: Held | undefined) =>
      held?.part === undefined ? undefined : jsonOf(held.part);
    return {
      ...apart,
      describe: (entries) => {
        for (const { slot, old, now, theirs } of cases) {
          describe(entries, slot, (entry) => {
            const conflicts: ParameterConflict[] = [...entry.conflicts];
            if (entry.kind === "created" && now.at === "host") {
              merged3(jsonIn(old), jsonIn(now), jsonIn(theirs), [], conflicts, () => false);
            }
            return { ...entry, parameters: changes(old, theirs), conflicts };
          });
        }
      },
      joined: (records, entries) => {
        for (const { slot, old, now, theirs } of cases) {
          const entry = entries.find(({ entityId }) => entityId === slot.part);
          const part = records.get(slot.part);
          if (part !== undefined) {
            if (now.at !== "part") {
              // The `part` of the incoming branch, with what the target changed in the opening.
              const json = merged3(
                jsonIn(old),
                jsonIn(now),
                jsonIn(theirs),
                [],
                [],
                (path) =>
                  entry?.kind === "restore" ||
                  (entry?.conflicts.some(
                    (conflict) => conflict.path === path && conflict.answer === "incoming",
                  ) ??
                    false),
              );
              if (json !== undefined) {
                records.set(slot.part, withJson(part, json as Json));
              }
            }
            continue;
          }
          let field = inHost(slot.detail, now);
          if (now.at === "part") {
            // Taken back or switched off as by the incoming branch, with what the target
            // changed in the `part`.
            field = inHost(slot.detail, theirs);
            const json = merged3(jsonIn(old), jsonIn(now), jsonIn(theirs), [], [], () => true);
            if (theirs.at === "host" && json !== undefined && !sameJson(json, jsonIn(theirs)!)) {
              field = valuesIn(slot.detail, json as Json);
            }
          }
          putIntoHost(records, slot, field);
        }
        return this.#asOnASide(records, [target, incoming]);
      },
      incomingJoined: (records) => {
        for (const { slot, old = undefined, theirs } of cases) {
          const before = old ?? theirs;
          const part = records.get(slot.part);
          if (part === undefined) {
            putIntoHost(records, slot, inHost(slot.detail, theirs.at === "part" ? before : theirs));
            continue;
          }
          const asIncoming = theirs.part !== undefined && sameJson(jsonOf(part), jsonIn(theirs)!);
          if (asIncoming ? theirs.at !== "part" : old?.at !== "part") {
            records.delete(slot.part);
            putIntoHost(records, slot, inHost(slot.detail, asIncoming ? theirs : before));
          }
        }
        return this.#asOnASide(records, [incoming, base]);
      },
    };
  }

  /**
   * Gives the details of the openings and `part`s among `taken`, which `result` has from the
   * branch `other` („Aus Branch übernehmen“), one place each in `result`: one the `current`
   * branch promoted stays promoted, with the values taken over; one the other branch took back
   * goes back with it, unless something still sits in its `part`.
   */
  takenOver(
    result: Records,
    taken: readonly string[],
    [common, current, other]: readonly [Records, Records, Records],
  ): Records {
    for (const slot of this.#slots) {
      if (!result.has(slot.host)) {
        continue;
      }
      if (taken.includes(slot.part)) {
        strip(result, slot);
        continue;
      }
      const own = this.#held(slot, current);
      const theirs = this.#held(slot, other);
      if (!taken.includes(slot.host) || own?.at !== "part" || theirs === undefined) {
        continue;
      }
      const filled = [...result.values()].some(({ record }) => record.hostId === slot.part);
      const wasPromoted = this.#held(slot, common)?.at === "part";
      if (!filled && (wasPromoted || theirs.at === "nowhere")) {
        result.delete(slot.part);
        continue;
      }
      let part = own.part!;
      if (theirs.part !== undefined) {
        const json = jsonOf(part);
        const values = valuesIn(slot.detail, jsonOf(theirs.part));
        const parameters = { ...parametersOf(json), [slot.detail.field]: values };
        part = withJson(part, { ...json, parameters });
      }
      setApart(result, slot, part);
    }
    return this.#asOnASide(result, [current, other]);
  }

  /**
   * The openings of the promoted details the entries `entries` keep or take that have no entry of
   * their own: an answer to the detail shows there too.
   */
  confirmedHosts(entries: readonly MergeEntry[]): string[] {
    return this.#slots
      .filter(({ host }) => !entries.some(({ entityId }) => entityId === host))
      .filter(({ part }) =>
        entries.some(
          ({ entityId, status }) =>
            entityId === part &&
            status.status === "decided" &&
            (status.answer === "keep" || status.answer === "take"),
        ),
      )
      .map(({ host }) => host);
  }

  /**
   * The openings of those details among `shown` whose record in `records` is another than in the
   * common state `base`: a promotion is one entry, but it changes the file of the opening too.
   */
  changedHosts(shown: ReadonlySet<string>, base: Records, records: Records): string[] {
    const jsonAt = (side: Records, id: string) => {
      const record = side.get(id);
      return record === undefined ? undefined : jsonOf(record);
    };
    return this.#slots
      .filter(({ part }) => shown.has(part))
      .map(({ host }) => host)
      .filter((host) => {
        const [old, now] = [jsonAt(base, host), jsonAt(records, host)];
        return old === undefined || now === undefined ? old !== now : !sameJson(old, now);
      });
  }

  /** `records` with each opening and `part` that is as one of `sides` has it as the record there. */
  #asOnASide(records: Records, sides: readonly Records[]): Records {
    for (const id of this.#slots.flatMap(({ host, part }) => [host, part])) {
      const record = records.get(id);
      const known =
        record === undefined
          ? undefined
          : sides
              .map((side) => side.get(id))
              .find(
                (other) => other !== undefined && sameJson(jsonOf(other), jsonOf(record)),
              );
      if (known !== undefined) {
        records.set(id, known);
      }
    }
    return records;
  }
}

/** The two states step 1 compares, with the details apart. */
interface DetailsOfStep1 {
  readonly base: Records;
  readonly target: Records;
  /** Gives the entry of a detail promoted or taken back the values that changed with it. */
  readonly describe: (entries: { entry: MergeEntry }[]) => void;
  /** The target after step 1 with each detail in one place again. */
  readonly joined: (records: Records) => Records;
}

/** The three states step 2 compares, with the details apart. */
interface DetailsOfStep2 {
  readonly base: Records;
  readonly target: Records;
  readonly incoming: Records;
  /** Likewise, and the contradictions of one the incoming branch promoted to the opening here. */
  readonly describe: (entries: { entry: MergeEntry }[]) => void;
  /** The result with each detail in one place and the values of both sides in it. */
  readonly joined: (
    records: Map<string, ResultRecord>,
    entries: readonly MergeEntry[],
  ) => Map<string, ResultRecord>;
  /** The incoming branch after the answers, for its floor plan. */
  readonly incomingJoined: (records: Records) => Records;
}

/** Changes the entry of the detail of `slot` in `entries` that is not one of a mere change. */
function describe(
  entries: { entry: MergeEntry }[],
  slot: Slot,
  change: (entry: MergeEntry) => MergeEntry,
): void {
  const raw = entries.find(({ entry }) => entry.entityId === slot.part);
  if (raw !== undefined && raw.entry.kind !== "updated") {
    raw.entry = change(raw.entry);
  }
}

/** What {@link onePartEach} makes of the sides of a merge. */
export interface OnePartEach {
  readonly sides: MockMergeSides;
  /** The Branch IDs that went into another ID, for the Zuordnungstabelle. */
  readonly mainIds: [string, string][];
  /** The Main IDs of the target that became others. */
  readonly moved: [string, string][];
  /** The new IDs in the incoming branch by its own. */
  readonly incoming: ReadonlyMap<string, string>;
  /** The IDs both sides created for the same detail of the same opening. */
  readonly same: ReadonlySet<string>;
}

/**
 * Gives each detail that more than one of `sides` has promoted under different IDs one ID, like
 * `one_part_each` of the kernel: a Main ID before a Branch ID, then a new one before that of the
 * common state, then that of the incoming branch into `main` (`keeps`), else of the target. The
 * other `part` goes into it with every reference to it. An ID of the target in the way moves up
 * into `main`; otherwise that ID is the result, as for two entities with the same new ID.
 */
export function onePartEach(
  sides: MockMergeSides,
  keeps: "target" | "incoming" | "targetAlways",
  numbers: ReadonlyMap<string, number> = new Map(),
  sameEntity: (id: string) => boolean = () => false,
): OnePartEach | string {
  const origins = ["base", "target", "incoming"] as const;
  const slots = new Map<string, Partial<Record<Origin, string>>>();
  for (const origin of origins) {
    const hosts = new Set((sides[origin].components ?? []).flatMap(({ hostId }) => hostId ?? []));
    for (const host of hosts) {
      for (const { id, detail } of partsOf(sides[origin], host)) {
        const key = `${host} ${detail.name}`;
        slots.set(key, { ...slots.get(key), [origin]: id });
      }
    }
  }
  const sameIds = new Set<string>();
  const mainIds: [string, string][] = [];
  const renamed: Record<Origin, Map<string, string>> = {
    base: new Map(),
    target: new Map(),
    incoming: new Map(),
  };
  if (slots.size === 0) {
    return { sides, mainIds, moved: [], incoming: renamed.incoming, same: sameIds };
  }
  const records = {
    base: mockRecords(sides.base),
    target: mockRecords(sides.target),
    incoming: mockRecords(sides.incoming),
  };
  const highest = new Map(numbers);
  const next = (prefix: string): string => {
    const ids = origins.flatMap((origin) => [...records[origin].keys()]);
    const number = highestNumber(ids, prefix, highest.get(prefix) ?? 0) + 1;
    highest.set(prefix, number);
    return numberedId(prefix, number);
  };
  for (const key of [...slots.keys()].sort()) {
    const host = key.split(" ")[0]!;
    const ids = slots.get(key)!;
    // An opening new on both sides with one ID may be two.
    const asIn = (origin: Origin) => {
      const record = records[origin].get(host);
      return record === undefined ? undefined : { record, origin };
    };
    if (
      !records.base.has(host) &&
      records.target.has(host) &&
      records.incoming.has(host) &&
      !same(asIn("target"), asIn("incoming")) &&
      !sameEntity(host)
    ) {
      continue;
    }
    if (ids.target !== undefined && ids.target === ids.incoming) {
      sameIds.add(ids.target);
    }
    let candidates = (["target", "incoming", "base"] as const).flatMap((origin) =>
      ids[origin] === undefined ? [] : [{ origin, id: ids[origin] }],
    );
    if (candidates.every(({ id }) => id === candidates[0]!.id)) {
      continue;
    }
    if (keeps === "targetAlways") {
      if (ids.target === undefined) {
        continue;
      }
      candidates = candidates.slice(0, 1);
    } else {
      const rank = ({ origin, id }: (typeof candidates)[number]) =>
        4 * Number(idForm(id)?.kind === "branch") +
        2 * Number(id === ids.base) +
        Number((origin === "target") === (keeps === "incoming"));
      candidates.sort((left, right) => rank(left) - rank(right));
    }
    // In the common state or the incoming branch no other entity may have it.
    const free = candidates.find(({ id }) =>
      (["base", "incoming"] as const).every(
        (origin) => ids[origin] === id || !records[origin].has(id),
      ),
    );
    if (free === undefined && keeps !== "incoming") {
      return candidates[0]!.id;
    }
    const stays = free?.id ?? next("part");
    for (const origin of ["target", "incoming", "base"] as const) {
      const id = ids[origin];
      if (id !== undefined && id !== stays) {
        renamed[origin].set(id, stays);
        if (idForm(id)?.kind === "branch" && !mainIds.some(([known]) => known === id)) {
          mainIds.push([id, stays]);
        }
      }
    }
    sameIds.add(stays);
  }
  for (const id of [...renamed.target.values()]) {
    if (records.target.has(id) && !renamed.target.has(id)) {
      const form = idForm(id);
      if (form?.kind !== "main" || keeps !== "incoming") {
        return id;
      }
      renamed.target.set(id, next(form.prefix));
    }
  }
  return {
    sides: {
      base: renamedState(sides.base, renamed.base),
      target: renamedState(sides.target, renamed.target),
      incoming: renamedState(sides.incoming, renamed.incoming),
    },
    mainIds,
    moved: [...renamed.target]
      .filter(([from]) => idForm(from)?.kind !== "branch")
      .sort(([left], [right]) => (left < right ? -1 : 1)),
    incoming: renamed.incoming,
    same: sameIds,
  };
}
