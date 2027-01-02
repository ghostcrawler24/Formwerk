import type { ReactNode } from "react";

import "./ViewPending.css";

/** The quiet hint `children` in the middle of a view the core has not drawn yet (#667). */
export function ViewPending({ children }: { children: ReactNode }) {
  return (
    <p className="view-pending" role="status">
      {children}
    </p>
  );
}
