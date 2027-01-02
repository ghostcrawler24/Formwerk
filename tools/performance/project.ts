/**
 * The projects the measuring scripts work on: they only read the source and work on a copy.
 */

import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { cpSync, existsSync, lstatSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

/** The root of the repository. */
export const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));

/** The variable with the folder of `Test-8`, which is not in the repository. */
export const TEST_8_VARIABLE = "FORMWERK_MEASURE_TEST_8";

/**
 * Copies the project `source` to `target`. A project without a repository gets one with a
 * commit, so that not every component is a Working Change; one with a repository loses its
 * remotes in the copy, so that no run can reach GitHub.
 */
export function copyProject(source: string, target: string, temporary: string): void {
  cpSync(source, target, { recursive: true, preserveTimestamps: true });
  const configuration = path.join(temporary, "gitconfig");
  writeFileSync(configuration, "");
  const git = (...args: string[]) => {
    const result = spawnSync("git", ["-C", target, ...args], {
      encoding: "utf8",
      env: { ...process.env, GIT_CONFIG_GLOBAL: configuration, GIT_CONFIG_NOSYSTEM: "1" },
    });
    if (result.status !== 0) {
      throw new Error(`git ${args.join(" ")}: ${result.stderr}`);
    }
    return result.stdout;
  };
  const repository = path.join(target, ".git");
  if (!existsSync(repository)) {
    git("init", "--quiet", "--initial-branch=main");
    git("config", "user.name", "Formwerk Messung");
    git("config", "user.email", "messung@formwerk.invalid");
    git("add", "--all");
    git("commit", "--quiet", "--message", "Ausgangsstand der Messung");
  } else if (lstatSync(repository).isDirectory()) {
    for (const remote of git("remote").split(/\r?\n/).filter(Boolean)) {
      git("remote", "remove", remote);
    }
  } else {
    // The .git file of a worktree leads back to the repository of the source.
    throw new Error(`${source} ist ein Worktree; gemessen wird nur ein eigenes Repository.`);
  }
}

/** The hash of all files in `folder`, by their paths and contents, with .git. */
export function folderHash(folder: string): string {
  const hash = createHash("sha256");
  const files = readdirSync(folder, { recursive: true, withFileTypes: true })
    .filter((entry) => !entry.isDirectory())
    .map((entry) => path.join(entry.parentPath, entry.name))
    .sort();
  for (const file of files) {
    const contents = createHash("sha256").update(readFileSync(file)).digest("hex");
    hash.update(`${path.relative(folder, file)}\0${contents}\n`);
  }
  return `${files.length} Dateien, sha256 ${hash.digest("hex")}`;
}

/** Fails if `folder` lies in the repository, where what a measurement leaves does not belong. */
export function requireOutside(folder: string, what: string): void {
  const relative = path.relative(REPOSITORY, path.resolve(folder));
  if (!relative.startsWith("..") && !path.isAbsolute(relative)) {
    throw new Error(what);
  }
}
