import { useEffect, useState } from "react";

import type { ComponentIssue } from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import { useInfobox, type InfoboxField } from "../layout/contract";
import type { SelectionTarget } from "./SelectionTarget";

/** What a closed issue says in its name in the row „Issues“. */
const CLOSED = "geschlossen";

/**
 * The row „Issues“ of the infobox (#413) while the calling component is mounted: with exactly
 * one component selected in `target`, the issues read last that mention it, also under its
 * Branch ID or an ID a merge renumbered (`componentIssues` of the core), open ones first, closed
 * ones faded with the note „geschlossen“; without any, no row. They are asked for anew when the
 * selection or `issues` (the list read last, e.g. after „Neu laden“ or a change of the model)
 * changes. A click hands the number of the issue to `onShow`.
 */
export function useIssuesInfobox(
  target: SelectionTarget | null,
  issues: unknown,
  onShow: (number: number) => void,
): void {
  const backend = useBackend();
  const [selectedId] = target !== null && target.ids.size === 1 ? target.ids : [];
  // The issues of the component `id`, as the core answered last.
  const [found, setFound] = useState<{ id: string; issues: ComponentIssue[] } | null>(null);
  useEffect(() => {
    if (selectedId === undefined) {
      return;
    }
    // Only the answer for the newest selection counts.
    let current = true;
    void backend.componentIssues(selectedId).then((result) => {
      if (current) {
        setFound({ id: selectedId, issues: result.status === "ok" ? result.data : [] });
      }
    });
    return () => {
      current = false;
    };
  }, [backend, selectedId, issues]);
  const shown = found !== null && found.id === selectedId ? found.issues : [];
  const fields: InfoboxField[] =
    shown.length === 0
      ? []
      : [
          {
            kind: "links",
            id: "issues",
            label: "Issues",
            links: shown.map((issue) => ({
              key: String(issue.number),
              text: `#${issue.number} ${issue.title}`,
              ...(issue.open ? {} : { faded: true, note: CLOSED }),
            })),
            onOpen: (key) => onShow(Number(key)),
          },
        ];
  useInfobox(fields);
}
