/**
 * Model Branches of the mock (#360): the rules of Git for the name of a branch and the
 * messages of the core, word for word (`version-control-git`, `check_branch_name`, and
 * `VersionControlError` in `version-control`). The branches themselves live in
 * {@link MockProject}, each with the state of its last Model Commit.
 */

/** The message of the core for the invalid branch name `name`; `null` for a valid one. */
export function branchNameError(name: string): string | null {
  const reason = invalidBranchName(name);
  return reason === null ? null : `„${name}“ ist kein gültiger Name für einen Branch: ${reason}`;
}

/** The core's message for a branch `name` that exists already. */
export function branchExists(name: string): string {
  return `Einen Branch „${name}“ gibt es schon.`;
}

/** The core's message for a branch `name` that does not exist. */
export function branchMissing(name: string): string {
  return `Einen Branch „${name}“ gibt es nicht.`;
}

/** The core's message for a view on the branch `name` without a commit yet (#385). */
export function branchWithoutCommit(name: string): string {
  return `Der Branch „${name}“ hat noch keinen Commit.`;
}

/** The core's message for a view on the branch `name` whose state lacks the Storey `storeyId` (#385). */
export function storeyMissingOnBranch(name: string, storeyId: string): string {
  return `Auf dem Branch „${name}“ gibt es keinen Storey „${storeyId}“.`;
}

/** The core's message for the branch `name` that is never deleted (`main`). */
export function branchNotDeletable(name: string): string {
  return `Der Branch „${name}“ lässt sich nicht löschen.`;
}

/** The core's message for the current branch `name`, which is not deleted. */
export function branchIsCurrent(name: string): string {
  return `Der Branch „${name}“ ist der aktuelle und lässt sich nicht löschen.`;
}

/** The core's message for a new branch before the first Model Commit. */
export const NO_COMMIT_YET = "Ein neuer Branch braucht einen ersten Model Commit.";

/** The core's message when Working Changes block the switch to `name`. */
export function switchBlocked(name: string): string {
  return `Der Branch „${name}“ lässt sich nicht wechseln: Es gibt Working Changes, die nicht committet sind.`;
}

/** Characters Git never allows in the name of a reference. */
const FORBIDDEN = ["~", "^", ":", "?", "*", "[", "\\"];

/** Which rule of Git `name` breaks, in the core's order and wording; `null` for none. */
function invalidBranchName(name: string): string | null {
  const whitespace = /\s/u;
  if (name === "") {
    return "Der Name ist leer.";
  }
  if (whitespace.test(name.at(-1) ?? "")) {
    return "Der Name darf nicht mit einem Leerzeichen enden.";
  }
  if (whitespace.test(name[0] ?? "")) {
    return "Der Name darf nicht mit einem Leerzeichen beginnen.";
  }
  if (whitespace.test(name)) {
    return "Der Name darf keine Leerzeichen enthalten.";
  }
  if (name.includes("..")) {
    return "Der Name darf nicht „..“ enthalten.";
  }
  const forbidden = [...name].find((character) => FORBIDDEN.includes(character));
  if (forbidden !== undefined) {
    return `Der Name darf das Zeichen „${forbidden}“ nicht enthalten.`;
  }
  if (/[\u0000-\u001f\u007f-\u009f]/u.test(name)) {
    return "Der Name darf keine Steuerzeichen enthalten.";
  }
  if (name.startsWith("-")) {
    return "Der Name darf nicht mit „-“ beginnen.";
  }
  if (name.endsWith(".")) {
    return "Der Name darf nicht mit „.“ enden.";
  }
  if (name.endsWith("/")) {
    return "Der Name darf nicht mit „/“ enden.";
  }
  if (name.startsWith("/")) {
    return "Der Name darf nicht mit „/“ beginnen.";
  }
  if (name.includes("//")) {
    return "Der Name darf nicht „//“ enthalten.";
  }
  const parts = name.split("/");
  if (parts.some((part) => part.startsWith("."))) {
    return "Kein Teil des Namens darf mit „.“ beginnen.";
  }
  if (parts.some((part) => part.endsWith(".lock"))) {
    return "Kein Teil des Namens darf mit „.lock“ enden.";
  }
  if (name.includes("@{")) {
    return "Der Name darf nicht „@{“ enthalten.";
  }
  if (name === "@") {
    return "Der Name darf nicht nur „@“ sein.";
  }
  if (name === "HEAD") {
    return "„HEAD“ ist als Name eines Branch nicht erlaubt.";
  }
  return null;
}
