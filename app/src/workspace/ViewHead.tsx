import type { ReactNode } from "react";

import "./ViewHead.css";

/**
 * The head of a view (#385): a strip along the top edge of a floor plan for what belongs to the
 * view as a whole rather than to a component in it, e.g. the band „Nur lesbar: variante“ of a
 * view on another Model Branch. Its parts are its `children`, side by side in the order given;
 * a further part, e.g. a switch of the view, is one child more.
 */
export function ViewHead({ children }: { children: ReactNode }) {
  return <div className="view-head">{children}</div>;
}
