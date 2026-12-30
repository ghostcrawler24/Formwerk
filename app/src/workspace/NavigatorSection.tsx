import type { ReactNode } from "react";

/**
 * A section of the Navigator: its title with `detail` behind it, e.g. the View it is about, and
 * `action` beside it, and below it its entries.
 */
export function NavigatorSection({
  title,
  detail,
  action,
  children,
}: {
  title: string;
  detail?: string | null;
  action?: ReactNode;
  children: ReactNode;
}) {
  return (
    <section className="navigator-section" aria-label={title}>
      <div className="navigator-head">
        <h4 className="navigator-title">{title}</h4>
        {detail === undefined || detail === null ? null : (
          <span className="navigator-detail" title={detail}>
            {detail}
          </span>
        )}
        {action}
      </div>
      {children}
    </section>
  );
}
