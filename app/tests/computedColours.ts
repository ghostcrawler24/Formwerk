/// <reference types="node" />
import { readFileSync, readdirSync, statSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const SRC = path.join(path.dirname(fileURLToPath(import.meta.url)), "../src");

/** Every `.css` file under `dir`, with `/`, in the order of the names. */
function stylesheetsUnder(dir: string): string[] {
  return readdirSync(dir)
    .sort()
    .flatMap((name) => {
      const full = path.join(dir, name);
      if (statSync(full).isDirectory()) {
        return stylesheetsUnder(full);
      }
      return full.endsWith(".css") ? [full] : [];
    });
}

// Vitest hands CSS imports to the tests empty, also with `?raw`: read from disk. The common
// file comes first, the stylesheets of the components after it (ADR 0009).
const common = path.join(SRC, "styles.css");
const styles = [common, ...stylesheetsUnder(SRC).filter((file) => file !== common)]
  .map((file) => readFileSync(file, "utf8"))
  .join("\n");

/**
 * The colours `element` shows with the stylesheet of the app, as the browser computes them:
 * the font colour and the background, each as written there (e.g. `#0a84ff`). jsdom loads
 * no stylesheet, orders matching rules by their place only, not by specificity, and drops
 * colours given by `var()`; so this reads the stylesheets of `src` itself (the common file
 * first, then those of the components) and takes, of the rules that match `element`, the one
 * with the highest specificity, the later one among equals, with the custom properties of
 * `:root` resolved. The font colour is inherited; a background left out is that of the parent. Rules for a state (`:hover`, `:focus`, `:active`), and
 * rules inside at-rules such as `@media`, stay out: the colours are those at rest.
 */
export function computedColours(element: Element): { color: string; background: string } {
  return {
    color: inherited(element, "color") ?? ROOT_COLOR,
    background: backgroundOf(element),
  };
}

/**
 * The value the stylesheet of the app gives `property` of `element` itself (e.g. `display`),
 * chosen like {@link computedColours} does, `null` if no rule sets it. Not inherited.
 */
export function computedProperty(element: Element, property: string): string | null {
  return cascaded(element, property);
}

/** The contrast ratio of the colours `a` and `b` (`#rgb` or `#rrggbb`) after WCAG 2, 1 to 21. */
export function contrastRatio(a: string, b: string): number {
  const [light, dark] = [luminance(a), luminance(b)].sort((x, y) => y - x);
  return (light + 0.05) / (dark + 0.05);
}

/** The font colour where no rule sets one. */
const ROOT_COLOR = "#000000";

interface Rule {
  readonly selector: string;
  readonly order: number;
  readonly style: ReadonlyMap<string, string>;
}

/** The rules of the stylesheet outside at-rules, parsed once: each selector of a rule. */
const RULES: readonly Rule[] = parse(styles);

/** The custom properties of `:root`, e.g. `--accent`. */
const VARIABLES: ReadonlyMap<string, string> = new Map(
  RULES.filter(({ selector }) => selector === ":root").flatMap(({ style }) =>
    [...style].filter(([name]) => name.startsWith("--")),
  ),
);

/** The rules of `css`, each selector with the declarations of its rule, as written. */
function parse(css: string): Rule[] {
  const text = css.replace(/\/\*[\s\S]*?\*\//g, "");
  const rules: Rule[] = [];
  let at = 0;
  for (let order = 0; ; order += 1) {
    const open = text.indexOf("{", at);
    if (open < 0) {
      return rules;
    }
    const prelude = text.slice(at, open).trim();
    if (prelude.startsWith("@")) {
      // Skips the block with the rules inside.
      let depth = 1;
      at = open + 1;
      while (depth > 0 && at < text.length) {
        depth += text[at] === "{" ? 1 : text[at] === "}" ? -1 : 0;
        at += 1;
      }
      continue;
    }
    const close = text.indexOf("}", open);
    const style = new Map(
      text
        .slice(open + 1, close)
        .split(";")
        .map((declaration) => declaration.split(":"))
        .filter((parts) => parts.length >= 2)
        .map(([name, ...value]) => [name.trim(), value.join(":").trim()] as const),
    );
    for (const selector of prelude.split(",")) {
      rules.push({ selector: selector.trim(), order, style });
    }
    at = close + 1;
  }
}

/** The value of `property` the cascade gives `element` itself, if any rule sets it. */
function cascaded(element: Element, property: string): string | null {
  let winner: { value: string; specificity: number; order: number } | null = null;
  for (const { selector, order, style } of RULES) {
    const value = style.get(property);
    if (value === undefined || !matches(element, selector)) {
      continue;
    }
    const candidate = { value, specificity: specificity(selector), order };
    if (
      winner === null ||
      candidate.specificity > winner.specificity ||
      (candidate.specificity === winner.specificity && candidate.order > winner.order)
    ) {
      winner = candidate;
    }
  }
  return winner === null ? null : resolve(winner.value);
}

/** The value of the inherited `property` of `element` or its nearest ancestor that has one. */
function inherited(element: Element, property: string): string | null {
  for (let at: Element | null = element; at !== null; at = at.parentElement) {
    const value = cascaded(at, property);
    if (value !== null) {
      return value;
    }
  }
  return null;
}

/** The background of `element`, from `background-color` or `background`, else its parent's. */
function backgroundOf(element: Element): string {
  for (let at: Element | null = element; at !== null; at = at.parentElement) {
    const value = cascaded(at, "background-color") ?? cascaded(at, "background");
    if (value !== null && value !== "transparent" && value !== "none") {
      return value;
    }
  }
  return "#ffffff";
}

/** Whether `selector` matches `element` at rest: not under the pointer, not focused. */
function matches(element: Element, selector: string): boolean {
  // The selector engine of jsdom counts the target of the last mouse event as hovered.
  if (/:(?:hover|active|focus)/.test(selector)) {
    return false;
  }
  try {
    return element.matches(selector);
  } catch {
    return false;
  }
}

/**
 * The specificity of `selector` as one number, ids before classes, attributes and
 * pseudo-classes before types; `:not()` and `:has()` count as their argument.
 */
function specificity(selector: string): number {
  const plain = selector.replace(/:(?:not|has)\(|\)/g, " ");
  const ids = plain.match(/#[\w-]+/g)?.length ?? 0;
  const classes =
    (plain.match(/\.[\w-]+/g)?.length ?? 0) +
    (plain.match(/\[[^\]]*\]/g)?.length ?? 0) +
    (plain.match(/(?<!:):[\w-]+/g)?.length ?? 0);
  const types = plain
    .replace(/\[[^\]]*\]/g, " ")
    .split(/[\s>+~]+/)
    .filter((part) => /^[a-z]/i.test(part)).length;
  return ids * 10_000 + classes * 100 + types;
}

/** `value` with every `var(--name)` replaced by that custom property of `:root`. */
function resolve(value: string): string {
  return value.replace(/var\((--[\w-]+)\)/g, (_, name: string) => VARIABLES.get(name) ?? "");
}

/** The relative luminance of `colour` (`#rgb` or `#rrggbb`) after WCAG 2. */
function luminance(colour: string): number {
  const hex = colour.replace("#", "");
  const full = hex.length === 3 ? [...hex].map((digit) => digit + digit).join("") : hex;
  const [r, g, b] = [0, 2, 4].map((at) => {
    const channel = parseInt(full.slice(at, at + 2), 16) / 255;
    return channel <= 0.03928 ? channel / 12.92 : ((channel + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}
