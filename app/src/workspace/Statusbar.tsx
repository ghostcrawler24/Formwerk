import { useStatus } from "../layout/contract";

/**
 * The status bar: the coordinates of the pointer, the scale of the view, the hint text and
 * the counters, as other components write them through the layout contract. A field nobody
 * writes shows what the status bar shows by itself: the placeholders of the template,
 * „x — · y —“ and „Bereit.“, nothing for the scale, and for the counters `counters`, the
 * Validation Errors and Warnings of the open project.
 */
export function Statusbar({ counters }: { counters: string }) {
  const status = useStatus();
  return (
    <div className="statusbar">
      <span className="statusbar-coordinates">{status.coordinates ?? "x — · y —"}</span>
      {status.scale !== null && <span className="statusbar-scale">{status.scale}</span>}
      <span className="statusbar-hint">{status.hint ?? "Bereit."}</span>
      <span className="statusbar-counters">{status.counters ?? counters}</span>
    </div>
  );
}
