import type { ChangeEntry } from "./BackendClient";

/**
 * What the core answers of the open project beside its state, by what makes an answer another one
 * (#628). A change of a wall leaves the notes, the CAD Attributes and the branches as they are, so
 * nobody has to ask for them again.
 *
 * - `components`: the components with their names and quantities, and which of them a view may
 *   select. A Building Material changes quantities and a Layer what may be selected, so the CAD
 *   Attributes and the Storeys count too, and so do the Views with their View Overrides and the
 *   Saved Views, which say what a floor plan shows.
 * - `identities`: which components and Storeys there are.
 * - `attributes`: the CAD Attributes, and the parameter lists, which offer them and the Storeys.
 * - `comments`: the Comment Threads, with the titles of their issues.
 * - `notes`: the notes.
 * - `repository`: the Model Branches, their last commits and the Remote.
 */
export const SUBJECTS = [
  "components",
  "identities",
  "attributes",
  "comments",
  "notes",
  "repository",
] as const;
export type Subject = (typeof SUBJECTS)[number];

/** What a change of the records of the project can change: all but the repository. */
const OF_RECORDS = SUBJECTS.filter((subject) => subject !== "repository");

/**
 * What the change `entry` of an accepted change can make another answer. A record whose folder
 * has no rule here can change every answer a record can: a new kind of record needs a rule only to
 * be asked for less.
 */
export function subjectsOf({ recordPath, operation }: ChangeEntry): readonly Subject[] {
  const [folder] = recordPath.split("/");
  switch (folder) {
    case "objects":
      return operation === "updated" ? ["components"] : ["components", "identities"];
    case "cad":
      return ["components", "attributes"];
    case "storeys.json":
      return ["components", "identities", "attributes"];
    // Each View with its View Overrides in its folder.
    case "views":
    case "saved-views":
      return ["components"];
    case "comments":
      return ["comments"];
    case "notes":
      return ["notes"];
    default:
      return OF_RECORDS;
  }
}
