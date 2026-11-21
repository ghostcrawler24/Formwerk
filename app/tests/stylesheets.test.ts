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

/**
 * What the common file keeps (ADR 0009): buttons, fields, dialog, the rule of every popup
 * (#400) and the grid of the shell.
 */
const FOUNDATION = /^(logo|btn|primary|field(-.*)?|dialog(-.*)?|popup|shell|shell--no-(left|right))$/;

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

describe("the side panels have no border of their own (#424)", () => {
  it("lets the separator draw the line between panel and middle", () => {
    const css = readFileSync(path.join(SRC, "layout/Shell.css"), "utf8");
    const rule = (name: string) =>
      [...css.matchAll(new RegExp(`\.${name}\s*\{([^}]*)\}`, "g"))].map((m) => m[1]).join("");
    expect(rule("shell-left")).not.toMatch(/border-(right|left)/);
    expect(rule("shell-right")).not.toMatch(/border-(right|left)/);
  });
});

/** A rule of a stylesheet: its selectors, one per entry, and its declarations by property. */
interface Rule {
  readonly selectors: string[];
  readonly declarations: Record<string, string>;
}

/** The rules of a stylesheet (without comments), those inside `@media` as well. */
function rulesOf(css: string): Rule[] {
  const text = css.replace(/\/\*[\s\S]*?\*\//g, "");
  return [...text.matchAll(/([^{}]+)\{([^{}]*)\}/g)].map((match) => ({
    selectors: match[1].split(",").map((selector) => selector.trim().replace(/\s+/g, " ")),
    declarations: Object.fromEntries(
      match[2]
        .split(";")
        .map((declaration) => declaration.split(":"))
        .filter((parts) => parts.length >= 2)
        .map(([property, ...value]) => [property.trim(), value.join(":").trim()]),
    ),
  }));
}

/** The rules of every stylesheet under `src`. */
function allRules(): Rule[] {
  return filesUnder(SRC, ".css").flatMap((file) =>
    rulesOf(readFileSync(path.join(SRC, file), "utf8")),
  );
}

/** What a rule for exactly `selector` declares as `property`, as a number of px. */
function pxOf(rules: Rule[], selector: string, property: string): number | undefined {
  const value = rules.find(
    (rule) => rule.selectors.includes(selector) && property in rule.declarations,
  )?.declarations[property];
  const px = value?.match(/^(\d+(?:\.\d+)?)px\b/);
  return px === null || px === undefined ? undefined : Number(px[1]);
}

/**
 * The forms of the dialogs, by their own class beside `dialog-form` (e.g. `accounts-form` of
 * „Konten“, `github-sign-in` of the sign-in at GitHub).
 */
function dialogForms(): string[] {
  const sources = filesUnder(SRC, ".tsx").map((file) => readFileSync(path.join(SRC, file), "utf8"));
  const forms = sources.flatMap((text) =>
    [...text.matchAll(/className="dialog-form ([\w-]+)/g)].map((match) => match[1]),
  );
  return [...new Set(forms)];
}

describe("no dialog and no popup scrolls sideways (#400)", () => {
  it("lets no form in a dialog demand more width than its dialog has", () => {
    const rules = allRules();
    const dialogWidth = pxOf(rules, ".dialog", "width")!;
    // Border box: the padding and the border on both sides are not the form's.
    const frame = 2 * (pxOf(rules, ".dialog", "padding")! + pxOf(rules, ".dialog", "border")!);
    const forms = dialogForms();
    expect(forms).toEqual(expect.arrayContaining(["accounts-form", "clone-form", "github-sign-in"]));
    const tooWide = forms.flatMap((form) => {
      const demand = pxOf(rules, `.${form}`, "min-width");
      const room = (pxOf(rules, `.dialog:has(.${form})`, "width") ?? dialogWidth) - frame;
      return demand !== undefined && demand > room ? [`${form}: ${demand}px in ${room}px`] : [];
    });
    expect(tooWide).toEqual([]);
  });

  it("gives „Konten“ a width of its own, wider than a dialog's", () => {
    const rules = allRules();
    expect(pxOf(rules, ".dialog:has(.accounts-form)", "width")).toBeGreaterThan(
      pxOf(rules, ".dialog", "width")!,
    );
  });

  it("keeps the rule against scrolling sideways at the dialog and at the popups", () => {
    const common = rulesOf(readFileSync(path.join(SRC, "styles.css"), "utf8"));
    const declared = (selector: string, property: string) =>
      common.find((rule) => rule.selectors.includes(selector) && property in rule.declarations)
        ?.declarations[property];
    for (const box of [".dialog", ".popup"]) {
      expect(declared(box, "overflow-x"), box).toBe("hidden");
      expect(declared(box, "overflow-wrap"), box).toBe("anywhere");
      expect(declared(`${box} > *`, "min-width"), `${box} > *`).toBe("0");
      expect(declared(`${box} > *`, "max-width"), `${box} > *`).toBe("100%");
    }
  });

  it("makes every menu a popup", () => {
    // An element with `role="menu"` names its classes right before its role.
    const menus = filesUnder(SRC, ".tsx").flatMap((file) =>
      [
        ...readFileSync(path.join(SRC, file), "utf8").matchAll(/className="([^"]*)"\s+role="menu"/g),
      ].map((match) => ({ file, classes: match[1].split(" ") })),
    );
    expect(menus.length).toBeGreaterThanOrEqual(4);
    expect(menus.filter((menu) => !menu.classes.includes("popup"))).toEqual([]);
  });
});
