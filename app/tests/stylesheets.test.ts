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

describe("the surfaces of the shell lie apart with a gap, like VS Code (#429)", () => {
  /** What the rules for exactly `selector` in `file` (under `src`) declare. */
  function declared(file: string, selector: string): Record<string, string> {
    const rules = rulesOf(readFileSync(path.join(SRC, file), "utf8"));
    return Object.assign(
      {},
      ...rules.filter((rule) => rule.selectors.includes(selector)).map((rule) => rule.declarations),
    );
  }

  /** The tracks of a `grid-template-columns`, without the names of its lines. */
  function tracksOf(columns: string): string[] {
    const tokens = columns.match(/\[[^\]]*\]|[\w-]+\((?:[^()]|\([^()]*\))*\)|[^\s[\]]+/g) ?? [];
    return tokens.filter((token) => !token.startsWith("["));
  }

  it("gives each of the four surfaces its background, a border of the line colour and corners of --radius-l", () => {
    const surface = declared("layout/Shell.css", ".shell-surface");
    expect(surface.border).toBe("1px solid var(--line)");
    expect(surface["border-radius"]).toBe("var(--radius-l)");
    expect(surface.background).toBe("var(--panel)");
    expect(surface.overflow).toBe("hidden");
  });

  it("lays a gap around every surface, never two side by side, in the background of the surfaces", () => {
    const common = readFileSync(path.join(SRC, "styles.css"), "utf8");
    expect(common).toMatch(/--shell-gap:\s*6px;/);
    // No colour of its own (the user, 21.11.2026): the border and the corners set the surfaces apart.
    expect(declared("styles.css", ".shell").background).toBe("var(--panel)");
    for (const shell of [
      ".shell",
      ".shell.shell--no-left",
      ".shell.shell--no-right",
      ".shell.shell--no-left.shell--no-right",
    ]) {
      const tracks = tracksOf(declared("styles.css", shell)["grid-template-columns"] ?? "");
      const gaps = tracks.map((track) => track === "var(--shell-gap)");
      // gap, surface, gap, surface, …, gap: the surfaces at the odd places, the gaps between.
      expect(gaps, shell).toEqual(tracks.map((_, index) => index % 2 === 0));
      expect(tracks.length, shell).toBeGreaterThanOrEqual(3);
    }
    // The row of the commands keeps the gap to the window edge as well.
    expect(declared("layout/Shell.css", ".shell-commandbar").margin).toMatch(/var\(--shell-gap\)/);
  });

  it("sets the infobox apart as a surface with the same gap and draws no line across the topbar (#430)", () => {
    const infobox = declared("layout/Infobox.css", ".infobox");
    const commandbar = declared("layout/Shell.css", ".shell-commandbar");
    // Its border and corners are those of every surface (`shell-surface`, see above); no line of
    // its own across the whole width.
    expect(Object.keys(infobox).filter((property) => property.startsWith("border"))).toEqual([]);
    expect(infobox.margin).toBe(commandbar.margin);
    expect(infobox.margin).toBe("var(--shell-gap) var(--shell-gap) 0");
    // Without fields it takes no space, its gap neither.
    expect(declared("layout/Infobox.css", ".infobox:empty").display).toBe("none");
    // Its fields scroll sideways, which the surface would cut off.
    expect(declared("layout/Infobox.css", ".infobox.shell-surface")["overflow-x"]).toBe("auto");
    // Those of a promoted detail break into rows instead (#648).
    const rows = declared("layout/Infobox.css", ".infobox.infobox-rows");
    expect(rows["flex-wrap"]).toBe("wrap");
    expect(rows.height).toBe("auto");
    // The menus of the commands (e.g. „Rückgängig-Verlauf“) fold out below the row, which the
    // surface would cut off (#466).
    expect(declared("layout/Shell.css", ".shell-commandbar.shell-surface").overflow).toBe("visible");
    // Below the last surface of the topbar the same gap to the panels and the middle.
    const topbar = declared("layout/Shell.css", ".shell-topbar");
    expect(topbar["padding-bottom"]).toBe("var(--shell-gap)");
    expect(Object.keys(topbar).filter((property) => property.startsWith("border"))).toEqual([]);
  });

  it("puts the separators of the side panels into the gap between panel and middle", () => {
    expect(declared("layout/Shell.css", ".separator--left")["grid-column"]).toBe(
      "left-end / center-start",
    );
    expect(declared("layout/Shell.css", ".separator--right")["grid-column"]).toBe(
      "center-end / right-start",
    );
    const dot = declared("layout/Separator.css", ".separator-grip > span");
    expect(dot.width).toBe("3px");
    expect(dot.height).toBe("3px");
    expect(dot["border-radius"]).toBe("50%");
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

/** An opening tag of JSX in a source file: its name and its attributes as written. */
interface JsxTag {
  readonly file: string;
  readonly name: string;
  readonly attributes: string;
}

/**
 * Every opening tag of JSX in the sources, whatever the order of its attributes: from its
 * name to the `>` outside braces and strings.
 */
function jsxTags(): JsxTag[] {
  return filesUnder(SRC, ".tsx").flatMap((file) => {
    const text = readFileSync(path.join(SRC, file), "utf8");
    return [...text.matchAll(/<([A-Za-z][\w.]*)(?=[\s>/])/g)].map((match) => {
      let depth = 0;
      let quote: string | null = null;
      let end = match.index + match[0].length;
      for (; end < text.length; end++) {
        const char = text[end];
        if (quote !== null) {
          quote = char === quote ? null : quote;
        } else if (char === '"' || char === "'" || char === "`") {
          quote = char;
        } else if (char === "{") {
          depth++;
        } else if (char === "}") {
          depth--;
        } else if (char === ">" && depth === 0) {
          break;
        }
      }
      return { file, name: match[1], attributes: text.slice(match.index + match[0].length, end) };
    });
  });
}

/** The names in the `className` of `tag`, also of an expression (its words). */
function classNamesOf(tag: JsxTag): string[] {
  const value = tag.attributes.match(/\bclassName=(?:"([^"]*)"|\{([^}]*)\})/);
  return (value?.[1] ?? value?.[2] ?? "").match(/[\w-]+/g) ?? [];
}

/**
 * The lists to choose from (`role="listbox"`) that stand in place in a panel or a dialog, no
 * popup: the entries of an attribute, the Layer-Kombinationen, the Oberflächen-Katalog.
 */
const IN_PLACE_LISTS = ["attribute-list", "layer-combination-list", "surface-catalog-list"];

describe("no dialog and no popup scrolls sideways (#400)", () => {
  it("lets no form in a dialog demand more width than its dialog has", () => {
    const rules = allRules();
    const dialogWidth = pxOf(rules, ".dialog", "width")!;
    // Border box: the padding and the border on both sides are not the form's.
    const frame = 2 * (pxOf(rules, ".dialog", "padding")! + pxOf(rules, ".dialog", "border")!);
    const forms = dialogForms();
    expect(forms).toEqual(expect.arrayContaining(["accounts-form", "clone-form", "github-sign-in", "view-appearance-form"]));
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

  it("makes every menu, list to choose from, tooltip and floating dialog a popup", () => {
    const tags = jsxTags();
    const roleOf = (tag: JsxTag) => tag.attributes.match(/\brole="(\w+)"/)?.[1];
    const notPopup = tags.flatMap((tag) => {
      const role = roleOf(tag);
      const classes = classNamesOf(tag);
      const fine =
        role === "menu" || role === "tooltip"
          ? classes.includes("popup")
          : role === "listbox"
            ? classes.includes("popup") || classes.some((name) => IN_PLACE_LISTS.includes(name))
            : role === "dialog"
              ? classes.includes("popup") || classes.includes("dialog")
              : true;
      return fine ? [] : [`${tag.file}: <${tag.name} ${role} ${classes.join(" ")}>`];
    });
    expect(tags.filter((tag) => roleOf(tag) === "menu").length).toBeGreaterThanOrEqual(4);
    expect(tags.filter((tag) => roleOf(tag) === "listbox").length).toBeGreaterThanOrEqual(3);
    expect(notPopup).toEqual([]);
  });

  it("gives every button that opens a menu or a list a popup to open", () => {
    const tags = jsxTags();
    const opening = tags.flatMap((tag) => {
      const opens = tag.attributes.match(/aria-haspopup=(?:"(\w+)"|\{[^}]*"(\w+)")/);
      return opens === null ? [] : [{ file: tag.file, role: opens[1] ?? opens[2] }];
    });
    expect(opening.length).toBeGreaterThanOrEqual(7);
    const without = opening.filter(
      ({ file, role }) =>
        // A ContextMenu is a menu with the class `popup` (see above).
        !(role === "menu" && tags.some((tag) => tag.file === file && tag.name === "ContextMenu")) &&
        !tags.some(
          (tag) =>
            tag.file === file &&
            tag.attributes.includes(`role="${role}"`) &&
            classNamesOf(tag).includes("popup"),
        ),
    );
    expect(without).toEqual([]);
  });
});

describe("every commit of the history is equally high (#425)", () => {
  /** What the rule for exactly `selector` in the stylesheet of the panel *Git* declares. */
  function declared(selector: string, property: string): string | undefined {
    const rules = rulesOf(readFileSync(path.join(SRC, "workspace/GitPanel.css"), "utf8"));
    return rules.find((rule) => rule.selectors.includes(selector) && property in rule.declarations)
      ?.declarations[property];
  }
  const px = (value: string | undefined) => Number(value?.match(/^(\d+)px$/)?.[1]);

  it("gives its two lines fixed heights that, with the padding, fill the row exactly", () => {
    // The row grows only with the details a click on the title unfolds below the lines.
    const [top, , bottom = top] = (declared(".git-commit-text", "padding") ?? "").split(" ");
    const lines =
      px(declared(".git-commit-line", "height")) + px(declared(".git-commit-meta", "height"));
    expect(lines + px(top) + px(bottom)).toBe(px(declared(".git-commit-row", "min-height")));
  });

  it("lets the title, the line below it and the branch names end with „…“ rather than wrap", () => {
    for (const selector of [".git-commit-head", ".git-commit-meta", ".git-branch-tag"]) {
      expect(declared(selector, "white-space"), selector).toBe("nowrap");
      expect(declared(selector, "text-overflow"), selector).toBe("ellipsis");
      expect(declared(selector, "overflow"), selector).toBe("hidden");
    }
    expect(declared(".git-branch-tags", "flex-wrap") ?? "nowrap").toBe("nowrap");
  });
});
