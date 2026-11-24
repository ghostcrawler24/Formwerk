import type { ProjectIdAlias } from "../backend/BackendClient";
import { splitReferences } from "./AiReferences";
import { earlierTooltip, findAlias } from "./IdAliases";

/**
 * The text of a commit (its title or description) with the `#` references to an entity that
 * has another ID now shown with the current one and the tooltip „früher …“ (#461, ADR 0019);
 * the text of a commit is never rewritten. Everything else stays as written, `#12` of an issue
 * included.
 */
export function CommitText({
  text,
  aliases,
}: {
  text: string;
  aliases: readonly ProjectIdAlias[] | undefined;
}) {
  return splitReferences(text).map((piece, position) => {
    if (piece.kind === "text") {
      return piece.text;
    }
    const { reference } = piece;
    const alias = findAlias(aliases, reference.id);
    if (alias === undefined) {
      return reference.text;
    }
    return (
      <span key={position} className="ai-ref" title={earlierTooltip(alias)}>
        {`#${alias.current}${reference.key === null ? "" : `.${reference.key}`}`}
      </span>
    );
  });
}
