/**
 * Which places of a buffer are taken: contiguous ranges, handed out into the first gap that is
 * large enough, otherwise after all others. It only counts; what lies in the places is the
 * caller's.
 */
export class Ranges {
  readonly #capacity: number;
  /** The gaps before {@link end}, in their order, no two of them adjacent. */
  #gaps: { readonly start: number; readonly size: number }[] = [];
  #end = 0;

  /** Of a buffer with `capacity` places, all of them free. */
  constructor(capacity: number) {
    this.#capacity = capacity;
  }

  /** The place after the last one taken. */
  get end(): number {
    return this.#end;
  }

  /** How many places before {@link end} are free. */
  get free(): number {
    return this.#gaps.reduce((sum, { size }) => sum + size, 0);
  }

  /** Takes `size` places; the first of them, or `null` if there is no room. */
  take(size: number): number | null {
    const index = this.#gaps.findIndex((gap) => gap.size >= size);
    if (index >= 0) {
      const gap = this.#gaps[index];
      const rest = { start: gap.start + size, size: gap.size - size };
      this.#gaps.splice(index, 1, ...(rest.size > 0 ? [rest] : []));
      return gap.start;
    }
    if (this.#end + size > this.#capacity) {
      return null;
    }
    const start = this.#end;
    this.#end += size;
    return start;
  }

  /** Gives back the `size` places from `start` on, a range taken before. */
  give(start: number, size: number): void {
    if (size === 0) {
      return;
    }
    let index = this.#gaps.findIndex((gap) => gap.start > start);
    index = index < 0 ? this.#gaps.length : index;
    let merged = { start, size };
    const after = this.#gaps[index];
    if (after !== undefined && start + size === after.start) {
      merged = { start, size: size + after.size };
      this.#gaps.splice(index, 1);
    }
    const before = this.#gaps[index - 1];
    if (before !== undefined && before.start + before.size === start) {
      merged = { start: before.start, size: before.size + merged.size };
      index -= 1;
      this.#gaps.splice(index, 1);
    }
    if (merged.start + merged.size === this.#end) {
      this.#end = merged.start;
    } else {
      this.#gaps.splice(index, 0, merged);
    }
  }
}
