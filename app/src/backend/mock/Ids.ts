/**
 * The ID-Schema of the mock (#454, ADR 0019), as the kernel has it in `id_scheme.rs`: on
 * *Main* new IDs are Main IDs `<prefix>-NNN`; in a branch with a Branch Code they are Branch
 * IDs `<prefix>~<code>-<random>`, whose random part comes from a random source. The mock
 * draws the same fixed sequence as the kernel in tests (mulberry32), so the parity seam sees
 * the same Branch IDs.
 */

/** The 32 characters of the random part of a Branch ID (Crockford's Base32, lower case). */
export const BRANCH_ID_ALPHABET = "0123456789abcdefghjkmnpqrstvwxyz";

/** Length of the random part of a Branch ID. */
export const BRANCH_ID_RANDOM_LENGTH = 6;

/** How new IDs are given out in the current state; on `main` and without Git *Main*. */
export type MockIdScheme = { readonly kind: "main" } | MockBranchIdScheme;

/** *Branch mit Code*: Branch IDs with the Branch Code `code` and random parts from `random`. */
export interface MockBranchIdScheme {
  readonly kind: "branch";
  readonly code: string;
  readonly random: MockIdRandom;
}

/** The form of an ID: a Main ID or a Branch ID, with its parts. */
export type IdForm =
  | { readonly kind: "main"; readonly prefix: string; readonly number: number }
  | {
      readonly kind: "branch";
      readonly prefix: string;
      readonly code: string;
      readonly random: string;
    };

/** The source of the random parts of Branch IDs, like `IdRandom` of the kernel. */
export class MockIdRandom {
  readonly #next: () => number;

  private constructor(next: () => number) {
    this.#next = next;
  }

  /** The fixed sequence of mulberry32 with `seed`: seed 1 gives `m23ynw`, `02smkj`, … . */
  static seeded(seed: number): MockIdRandom {
    let state = seed >>> 0;
    return new MockIdRandom(() => {
      state = (state + 0x6d2b79f5) >>> 0;
      let t = Math.imul(state ^ (state >>> 15), state | 1);
      t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
      return (t ^ (t >>> 14)) >>> 0;
    });
  }

  /** Real random parts. */
  static system(): MockIdRandom {
    return new MockIdRandom(() => crypto.getRandomValues(new Uint32Array(1))[0]);
  }

  /** The next random part: six characters from the upper 30 bits of one 32-bit draw. */
  nextRandomPart(): string {
    const draw = this.#next();
    let part = "";
    for (let position = 0; position < BRANCH_ID_RANDOM_LENGTH; position++) {
      part += BRANCH_ID_ALPHABET[(draw >>> (27 - 5 * position)) & 31];
    }
    return part;
  }
}

/** *Branch mit Code* `code` with random parts from `random`; `null` for no Branch Code. */
export function branchIdScheme(code: string, random: MockIdRandom): MockBranchIdScheme | null {
  return isBranchCode(code) ? { kind: "branch", code, random } : null;
}

/**
 * A new Branch ID with `prefix` in the branch of `scheme`, drawn again while `taken` holds it
 * (the IDs and `branchId` of the state and the IDs given out before); it joins `taken`.
 */
export function nextBranchId(
  prefix: string,
  scheme: MockBranchIdScheme,
  taken: Set<string>,
): string {
  for (;;) {
    const id = `${prefix}~${scheme.code}-${scheme.random.nextRandomPart()}`;
    if (!taken.has(id)) {
      taken.add(id);
      return id;
    }
  }
}

/** The form of `id`; `null` for an ID of neither form, such as `storey-ground`. */
export function idForm(id: string): IdForm | null {
  const tilde = id.indexOf("~");
  if (tilde < 0) {
    const match = /^(.+)-(\d+)$/.exec(id);
    return match === null ? null : { kind: "main", prefix: match[1], number: Number(match[2]) };
  }
  const prefix = id.slice(0, tilde);
  const rest = id.slice(tilde + 1);
  const hyphen = rest.indexOf("-");
  if (hyphen < 0) {
    return null;
  }
  const code = rest.slice(0, hyphen);
  const random = rest.slice(hyphen + 1);
  const randomPart =
    random.length === BRANCH_ID_RANDOM_LENGTH &&
    [...random].every((character) => BRANCH_ID_ALPHABET.includes(character));
  return prefix !== "" && isBranchCode(code) && randomPart
    ? { kind: "branch", prefix, code, random }
    : null;
}

/** Whether `code` is a Branch Code: 1 to 4 characters `A–Z` and `0–9`, a letter first. */
export function isBranchCode(code: string): boolean {
  return /^[A-Z][A-Z0-9]{0,3}$/.test(code);
}
