/// <reference types="node" />
import { readFileSync, readdirSync, statSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

import { describe, expect, it } from "vitest";

const SRC = path.join(path.dirname(fileURLToPath(import.meta.url)), "../src");

/** All stylesheets under `dir`, relative to `src` (with `/`). */
function stylesheets(dir: string): string[] {
  return readdirSync(dir).flatMap((name) => {
    const full = path.join(dir, name);
    if (statSync(full).isDirectory()) {
      return stylesheets(full);
    }
    return full.endsWith(".css") ? [path.relative(SRC, full).split(path.sep).join("/")] : [];
  });
}

/** The CSS of a file without its comments. */
function read(file: string): string {
  return readFileSync(path.join(SRC, file), "utf8").replace(/\/\*[\s\S]*?\*\//g, "");
}

/** Every rounding a stylesheet declares, e.g. `border-radius: 3px` in `Viewport.css`. */
function roundings(): { where: string; value: string }[] {
  return stylesheets(SRC).flatMap((file) =>
    [...read(file).matchAll(/(border(?:-[a-z]+){0,2}-radius)\s*:\s*([^;}]+)/g)].map((match) => ({
      where: `${file}: ${match[1]}`,
      value: match[2].trim(),
    })),
  );
}

describe("corner radii (#274)", () => {
  it("sets the radius tokens to 1 / 2 / 3 / 4 / 5 px", () => {
    const common = read("styles.css");
    const tokens = Object.fromEntries(
      [...common.matchAll(/--radius-(xs|s|m|l|xl)\s*:\s*([^;]+);/g)].map((match) => [
        match[1],
        match[2].trim(),
      ]),
    );
    expect(tokens).toEqual({ xs: "1px", s: "2px", m: "3px", l: "4px", xl: "5px" });
  });

  it("names a token, 50% or 0 for every rounding", () => {
    const all = roundings();
    expect(all.length).toBeGreaterThan(20);
    const allowed = /^(var\(--radius-(xs|s|m|l|xl)\)|50%|0)$/;
    const strangers = all.filter((rounding) => !allowed.test(rounding.value));
    expect(strangers).toEqual([]);
  });

  it("rounds the dialog with the largest token", () => {
    const common = read("styles.css");
    const dialog = common.match(/\n\.dialog\s*\{([^}]*)\}/);
    expect(dialog?.[1]).toMatch(/border-radius:\s*var\(--radius-xl\)/);
  });

  it("rounds the surfaces of the shell, which lie apart with a gap, with --radius-l (#429)", () => {
    const shell = read("layout/Shell.css");
    const surface = shell.match(/\n\.shell-surface\s*\{([^}]*)\}/);
    expect(surface?.[1]).toMatch(/border-radius:\s*var\(--radius-l\)/);
  });
});
