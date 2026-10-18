import { useStatus } from "../layout/contract";

/**
 * The status bar: the coordinates of the pointer, the hint text and the counters, as other
 * components write them through the layout contract. A field nobody writes shows its
 * placeholder, like the template: „x — · y —“, „Bereit.“ and nothing for the counters.
 */
export function Statusbar() {
  const status = useStatus();
  return (
    <div className="statusbar">
      <span className="statusbar-coordinates">{status.coordinates ?? "x — · y —"}</span>
      <span className="statusbar-hint">{status.hint ?? "Bereit."}</span>
      <span className="statusbar-counters">{status.counters}</span>
    </div>
  );
}
