import { useEffect, type ReactNode } from "react";

/** The kinds of views of the middle: a floor plan and the 3D view. */
export type ViewKind = "floor-plan" | "3d";

/**
 * What the workspace knows of the view shown (#393): its kind, and the branch it shows when it
 * is a view only to look at on a Model Branch (`null` on the current branch). `kind` is `null`
 * once the view is gone.
 */
export type ShownHandler = (kind: ViewKind | null, branch: string | null) => void;

/**
 * Tells `onShown` what view is shown, while the calling view is mounted (only the active tab
 * is), and that it is gone at the end: so the panel *Kommentare* shows the comments of the
 * branch of the view shown, and „View auf Branch öffnen“ opens a view of the kind shown last.
 */
export function ShownView({
  kind,
  branch,
  onShown,
  children,
}: {
  kind: ViewKind;
  branch: string | null;
  onShown: ShownHandler;
  children: ReactNode;
}) {
  useEffect(() => {
    onShown(kind, branch);
    return () => onShown(null, null);
  }, [kind, branch, onShown]);
  return children;
}
