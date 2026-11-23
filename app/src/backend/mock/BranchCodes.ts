/**
 * Branch Codes of the mock (#455, ADR 0019): the same rules as the Project Kernel, whose
 * messages the mock repeats word for word.
 */

/** Whether `code` is a Branch Code: 1 to 4 characters of A–Z and 0–9, a letter first. */
export function isBranchCode(code: string): boolean {
  return /^[A-Z][A-Z0-9]{0,3}$/.test(code);
}

/**
 * The code suggested for a branch `name`: the initials of its words, at most three, or the
 * first two letters of a single word, in capitals. Words are separated by `-`, `_`, spaces,
 * `/` and digits and begin at a capital after a lower-case letter. If `isTaken` says the code
 * is, a digit from 2 to 9 is appended, the first one that is not (the one with 9 if all are);
 * a name without a letter gives `BR`.
 */
export function suggestBranchCode(name: string, isTaken: (code: string) => boolean): string {
  const words = wordsOf(name);
  const base =
    words.length === 0
      ? "BR"
      : words.length === 1
        ? words[0].slice(0, 2)
        : words
            .slice(0, 3)
            .map((word) => word[0])
            .join("");
  if (!isTaken(base)) {
    return base;
  }
  let last = base;
  for (let digit = 2; digit <= 9; digit += 1) {
    last = `${base}${digit}`;
    if (!isTaken(last)) {
      break;
    }
  }
  return last;
}

/** The words of a branch name in capitals, letters of A–Z only. */
function wordsOf(name: string): string[] {
  const words: string[] = [];
  let word = "";
  let previousLower = false;
  for (const character of name) {
    if (/^[A-Za-z]$/.test(character)) {
      const upper = character === character.toUpperCase();
      if (upper && previousLower && word !== "") {
        words.push(word);
        word = "";
      }
      previousLower = !upper;
      word += character.toUpperCase();
    } else if (/^\p{L}$/u.test(character)) {
      // A letter beyond A–Z (ä, é): left out, but no separator.
    } else {
      previousLower = false;
      if (word !== "") {
        words.push(word);
        word = "";
      }
    }
  }
  if (word !== "") {
    words.push(word);
  }
  return words;
}

/** Why `code` cannot be a Branch Code given the `taken` ones (code → branch); `null` if it can. */
export function branchCodeProblem(code: string, taken: ReadonlyMap<string, string>): string | null {
  if (!isBranchCode(code)) {
    return `Das Kürzel „${code}“ ist ungültig: erlaubt sind 1 bis 4 Zeichen, Großbuchstaben und Ziffern, mit einem Buchstaben am Anfang.`;
  }
  const branch = taken.get(code);
  return branch === undefined ? null : `Das Kürzel „${code}“ hat schon der Branch „${branch}“.`;
}
