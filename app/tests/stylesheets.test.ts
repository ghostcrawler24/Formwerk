/// <reference types="node" />
import { readFileSync, readdirSync, statSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

import { describe, expect, it } from "vitest";

const SRC = path.join(path.dirname(fileURLToPath(import.meta.url)), "../src");

/** All files under `dir` (relative to `src`, with `/`) that end with `suffix`. */
function filesUnder(dir: string, suffix: string): string[] {
  return readdirSync(dir).flatMap((name) => {
    const full = path.join(dir, name);
    if (statSync(full).isDirectory()) {
      return filesUnder(full, suffix);
    }
    return full.endsWith(suffix) ? [path.relative(SRC, full).split(path.sep).join("/")] : [];
  });
}

/** The class names a stylesheet names in its selectors (not in declarations, not in comments). */
function classesOf(css: string): Set<string> {
  const text = css.replace(/\/\*[\s\S]*?\*\//g, "").replace(/\{[^{}]*\}/g, "{}");
  return new Set([...text.matchAll(/\.([A-Za-z][\w-]*)/g)].map((match) => match[1]));
}

/** What the common file keeps (ADR 0009): buttons, fields, dialog and the grid of the shell. */
const FOUNDATION = /^(logo|btn|primary|field(-.*)?|dialog(-.*)?|shell|shell--no-(left|right))$/;

describe("stylesheets next to the component (#242)", () => {
  it("keeps no rule of a component in the common file", () => {
    const common = readFileSync(path.join(SRC, "styles.css"), "utf8");
    const strangers = [...classesOf(common)].filter((name) => !FOUNDATION.test(name));
    expect(strangers).toEqual([]);
  });

  it("imports every other stylesheet from a component next to it", () => {
    const sheets = filesUnder(SRC, ".css").filter((file) => file !== "styles.css");
    expect(sheets.length).toBeGreaterThan(10);
    const sources = filesUnder(SRC, ".tsx").map((file) => ({
      dir: path.posix.dirname(file),
      text: readFileSync(path.join(SRC, file), "utf8"),
    }));
    const orphans = sheets.filter((sheet) => {
      const dir = path.posix.dirname(sheet);
      const name = path.posix.basename(sheet);
      return !sources.some(
        (source) => source.dir === dir && source.text.includes(`import "./${name}";`),
      );
    });
    expect(orphans).toEqual([]);
  });

  it("keeps the colours of the preview in variables", () => {
    const picture = readFileSync(path.join(SRC, "preview/PreviewPicture.tsx"), "utf8");
    expect(picture).not.toMatch(/stopColor[^#\n]{0,6}#/);
  });
});
