import type { OpenPalette, PaletteEntry } from "./PetPalette";

/**
 * The open Pet Palette `palette` at the pointer, over the view: a small menu with one entry
 * per action. The first has the focus, so it is preselected and Enter chooses it; a click
 * on an entry chooses it, and the choice goes to `onChoose`.
 */
export function PetPaletteView({
  palette,
  onChoose,
}: {
  palette: OpenPalette;
  onChoose: (entry: PaletteEntry) => void;
}) {
  return (
    <div
      className="pet-palette"
      role="menu"
      aria-label="Pet Palette"
      style={{ left: `${palette.offset.x}px`, top: `${palette.offset.y}px` }}
    >
      {palette.entries.map((entry, index) => (
        <button
          key={entry.id}
          type="button"
          className="btn"
          role="menuitem"
          autoFocus={index === 0}
          onClick={() => onChoose(entry)}
        >
          {entry.label}
        </button>
      ))}
    </div>
  );
}
