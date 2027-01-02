import type { ScenePlanKey, StoreyScene } from "../backend/BackendClient";

/** Any JSON object: what it holds under a name. */
type Fields = Readonly<Record<string, unknown>>;

/** The lists of a scene whose entries the key of their component covers with every field. */
const PLAN_PIECES: ReadonlySet<string> = new Set<keyof StoreyScene>([
  "cutPolygons",
  "outlines",
  "lines",
]);

/** From how many entries on a list is worth an entry in {@link KEPT}. */
const LONG = 100;

/**
 * What each scene and each long list became when it was compared last. Another setting of a view
 * leaves all others as the very objects that came before (#666): nobody goes through them again.
 */
const KEPT = new WeakMap<object, unknown>();

/**
 * `after`, with everything in it that equals its counterpart in `before` replaced by that one, so
 * that what stayed the same is also the same object, although every state comes anew from JSON;
 * `before` itself if all of it is equal. Neither of the two is ever changed: where only a part
 * stayed, the objects around it are new.
 *
 * It knows no field of the state: it compares objects by their fields and lists by their entries,
 * one that got longer or shorter from both ends. Only for the pieces of the floor plan, by far
 * most of a state, it takes the word of the key of the pieces instead (`piecesKey`, #666; the Plan
 * Key without one, #624), wherever a scene has them: another Pen Set leaves the pieces the same;
 * all the rest of a scene (the order of its components, `locked`, `wireframe`, `aiAccess`, the
 * `appearances`) no key covers, so it is compared. The numbers of a mesh are
 * never here: the Mesh Key stands for them (#623).
 */
export function keepEqual<Value>(before: unknown, after: Value): Value {
  return keep(before, after) as Value;
}

function keep(before: unknown, after: unknown): unknown {
  if (before === after || !isObject(before) || !isObject(after)) {
    return after;
  }
  if (KEPT.get(after) === before) {
    return before;
  }
  const kept = keepObject(before, after);
  if (Array.isArray(after) ? after.length >= LONG : "planKeys" in after) {
    KEPT.set(after, kept);
  }
  return kept;
}

function keepObject(before: object, after: object): unknown {
  if (Array.isArray(before) || Array.isArray(after)) {
    return Array.isArray(before) && Array.isArray(after) ? keepList(before, after) : after;
  }
  return isFields(before) && isFields(after) ? keepFields(before, after) : after;
}

function keepFields(before: Fields, after: Fields): Fields {
  const names = Object.keys(after);
  const samePlan = samePlanIn(before, after);
  const kept = names.map((name) =>
    samePlan !== null && PLAN_PIECES.has(name)
      ? keepPieces(before[name], after[name], samePlan)
      : keep(before[name], after[name]),
  );
  if (
    names.length === Object.keys(before).length &&
    names.every((name, index) => kept[index] === before[name] && name in before)
  ) {
    return before;
  }
  return names.every((name, index) => kept[index] === after[name])
    ? after
    : Object.fromEntries(names.map((name, index) => [name, kept[index]]));
}

function keepList(before: readonly unknown[], after: readonly unknown[]): readonly unknown[] {
  const kept = [...after];
  const shorter = Math.min(before.length, after.length);
  let front = 0;
  let back = 0;
  if (before.length !== after.length) {
    // An entry more or less, e.g. a new wall: the others keep their counterparts on both sides.
    const stays = (was: number, is: number) => {
      kept[is] = keep(before[was], after[is]);
      return kept[is] === before[was];
    };
    while (front < shorter && stays(front, front)) {
      front += 1;
    }
    while (back < shorter - front && stays(before.length - 1 - back, after.length - 1 - back)) {
      back += 1;
    }
  }
  for (let index = front; index < shorter - back; index++) {
    kept[index] = keep(before[index], after[index]);
  }
  return oneOf(kept, before, after);
}

/**
 * The IDs of the components with the same pieces in both scenes, by their keys; `null` if these are
 * no scenes with Plan Keys.
 */
function samePlanIn(before: Fields, after: Fields): ReadonlySet<string> | null {
  if (!Array.isArray(before.planKeys) || !Array.isArray(after.planKeys)) {
    return null;
  }
  const [old, now]: (readonly ScenePlanKey[])[] = [before.planKeys, after.planKeys];
  const keyOf = ({ piecesKey, planKey }: ScenePlanKey) => piecesKey ?? planKey;
  const keys = new Map(old!.map((key) => [key.entityId, keyOf(key)]));
  return new Set(
    now!
      .filter((key) => keys.get(key.entityId) === keyOf(key))
      .map(({ entityId }) => entityId),
  );
}

/** The pieces `after` of a floor plan, those of the components `same` taken from `before`. */
function keepPieces(before: unknown, after: unknown, same: ReadonlySet<string>): unknown {
  if (!Array.isArray(before) || !Array.isArray(after)) {
    return after;
  }
  const pieces = new Map<string, unknown[]>();
  for (const piece of before as readonly { entityId: string }[]) {
    if (same.has(piece.entityId)) {
      const own = pieces.get(piece.entityId);
      if (own === undefined) {
        pieces.set(piece.entityId, [piece]);
      } else {
        own.push(piece);
      }
    }
  }
  // The key covers the order of the pieces of its component, so the n-th is the n-th.
  const taken = new Map<string, number>();
  const kept = (after as readonly { entityId: string }[]).map((piece) => {
    const place = taken.get(piece.entityId) ?? 0;
    taken.set(piece.entityId, place + 1);
    return pieces.get(piece.entityId)?.[place] ?? piece;
  });
  return oneOf(kept, before, after);
}

/** `kept`, as `before` or `after` if it has the very entries of that: no list is copied for nothing. */
function oneOf(
  kept: readonly unknown[],
  before: readonly unknown[],
  after: readonly unknown[],
): readonly unknown[] {
  return theSame(kept, before) ? before : theSame(kept, after) ? after : kept;
}

function theSame(left: readonly unknown[], right: readonly unknown[]): boolean {
  return left.length === right.length && left.every((entry, index) => entry === right[index]);
}

function isObject(value: unknown): value is object {
  return typeof value === "object" && value !== null;
}

/** Whether `value` is an object as JSON has it, no `Map` or class. */
function isFields(value: object): value is Fields {
  return Object.getPrototypeOf(value) === Object.prototype;
}
