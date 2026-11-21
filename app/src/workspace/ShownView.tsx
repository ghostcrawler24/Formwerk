import { useEffect, type ReactNode } from "react";

/** The kinds of views of the middle: a floor plan and the 3D view. */
export type ViewKind = "floor-plan" | "3d";

/**
 * The view shown (#393): the ID of its tab, its kind, the Storey of a floor plan (`null` in 3D)
 * and the branch it shows when it is a view only to look at on a Model Branch (`null` when it
 * shows the state of the current branch).
 */
export interface ShownViewInfo {
  readonly id: string;
  readonly kind: ViewKind;
  readonly storeyId: string | null;
  readonly branch: string | null;
}

/** What the workspace hears of the view shown; `null` once the view is gone. */
export type ShownHandler = (view: ShownViewInfo | null) => void;

/**
 * Tells `onShown` what view is shown, while the calling view is mounted (only the active tab
 * is), and that it is gone at the end; the one way a view says it is shown: so F2 in 3D goes to
 * the floor plan shown last, the panel *Kommentare* shows the comments of the branch of the view
 * shown, and „View auf Branch öffnen“ opens a view of the kind shown last.
 */
export function ShownView({
  id,
  kind,
  storeyId,
  branch,
  onShown,
  children,
}: ShownViewInfo & {
  onShown: ShownHandler;
  children: ReactNode;
}) {
  useEffect(() => {
    onShown({ id, kind, storeyId, branch });
    return () => onShown(null);
  }, [id, kind, storeyId, branch, onShown]);
  return children;
}
