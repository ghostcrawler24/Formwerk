import { Fragment, useEffect, useState } from "react";
import "./MaterialPriorityView.css";

/** A Building Material in the view „Nach Priorität“: its draft, name and priority. */
export interface PriorityMaterial {
  /** The key of its draft in the attribute editor. */
  readonly key: string;
  readonly name: string;
  /** `null` while its field „Verschneidungspriorität“ holds no valid value. */
  readonly priority: number | null;
}

/** The lowest and the highest intersection priority, as validation allows them. */
const LOWEST = 0;
const HIGHEST = 999;

/**
 * „Liste“ or „Nach Priorität“, the two views of the editor „Baustoffe“ (#183), as two
 * buttons of which one is checked.
 */
export function MaterialViewSwitch({
  byPriority,
  onChange,
}: {
  byPriority: boolean;
  onChange: (byPriority: boolean) => void;
}) {
  return (
    <div className="attribute-views" role="radiogroup" aria-label="Ansicht">
      {[
        { label: "Liste", checked: !byPriority },
        { label: "Nach Priorität", checked: byPriority },
      ].map(({ label, checked }) => (
        <button
          key={label}
          type="button"
          role="radio"
          className="btn"
          aria-checked={checked}
          onClick={() => onChange(label !== "Liste")}
        >
          {label}
        </button>
      ))}
    </div>
  );
}

/**
 * The view „Nach Priorität“ of the editor „Baustoffe“ (#183): every Building Material of
 * `materials` on the level of its intersection priority, the highest at the top, those of
 * equal priority side by side on one level; one without a valid priority at the bottom.
 * A click on a material chooses it (`onChoose`), the chosen one is pressed.
 *
 * A material dragged onto a level gets its priority. Dragged into the gap between two
 * levels (or above the first, below the last), it gets the middle between its new
 * neighbours, rounded down, counting 1000 above the first and -1 below the last; with no
 * number free between them, the neighbours in the direction of the drag move on by 1 each
 * until there is room (against it where the drag runs into 0 or 999). So as few materials
 * as possible change; a material dropped next to its own level keeps its priority. The new
 * priorities go to `onPriorities`, by key of the material.
 */
export function MaterialPriorityView({
  materials,
  chosen,
  onChoose,
  onPriorities,
}: {
  materials: readonly PriorityMaterial[];
  chosen: string | null;
  onChoose: (key: string) => void;
  onPriorities: (priorities: ReadonlyMap<string, number>) => void;
}) {
  const [dragged, setDragged] = useState<string | null>(null);
  const levels = levelsOf(materials);
  const valued = levels.filter(
    (candidate): candidate is Level & { priority: number } => candidate.priority !== null,
  );
  const unvalued = levels.find((level) => level.priority === null);

  // A release anywhere ends the drag; one over a level or a gap has dropped it before.
  useEffect(() => {
    if (dragged === null) {
      return;
    }
    const end = () => setDragged(null);
    window.addEventListener("pointerup", end);
    return () => window.removeEventListener("pointerup", end);
  }, [dragged]);

  const drop = (target: Drop) => {
    if (dragged === null) {
      return;
    }
    const priorities = droppedPriorities(materials, dragged, target);
    if (priorities.size > 0) {
      onPriorities(priorities);
    }
  };

  /** The gap below the level `above` and above the level `below`, `null` at either end. */
  const gap = (above: number | null, below: number | null) => (
    <li
      role="separator"
      className="priority-gap"
      aria-label={
        above === null
          ? "Ganz oben"
          : below === null
            ? "Ganz unten"
            : `Zwischen ${above} und ${below}`
      }
      onPointerUp={() => drop({ above, below })}
    />
  );

  /** The level of `priority` (`null`: none valid) with its materials to choose and drag. */
  const level = (priority: number | null, onLevel: readonly PriorityMaterial[]) => (
    <li
      className="priority-level"
      aria-label={priority === null ? "Ohne gültige Priorität" : `Priorität ${priority}`}
      onPointerUp={() => {
        if (priority !== null) {
          drop({ level: priority });
        }
      }}
    >
      <span className="priority-number">{priority ?? "–"}</span>
      {onLevel.map((material) => (
        <button
          key={material.key}
          type="button"
          className="priority-material"
          aria-pressed={material.key === chosen}
          onPointerDown={(event) => {
            if (event.button === 0) {
              setDragged(material.key);
            }
          }}
          onClick={() => onChoose(material.key)}
        >
          {material.name}
        </button>
      ))}
    </li>
  );

  return (
    <ol
      className={dragged === null ? "priority-levels" : "priority-levels dragging"}
      aria-label="Nach Priorität"
    >
      {gap(null, valued[0]?.priority ?? null)}
      {valued.map(({ priority, materials: onLevel }, index) => (
        <Fragment key={priority}>
          {level(priority, onLevel)}
          {gap(priority, valued[index + 1]?.priority ?? null)}
        </Fragment>
      ))}
      {unvalued === undefined ? null : level(null, unvalued.materials)}
    </ol>
  );
}

/** A level of the view: a priority (`null`: none valid) and the materials with it. */
interface Level {
  readonly priority: number | null;
  readonly materials: readonly PriorityMaterial[];
}

/**
 * Where a material is dropped: on the level of a priority, or into the gap below the level
 * `above` and above the level `below` (`null`: above the first or below the last level).
 */
type Drop =
  | { readonly level: number }
  | { readonly above: number | null; readonly below: number | null };

/**
 * The levels of `materials`, the highest priority first and those without a valid one
 * last; on each level the materials in their order.
 */
function levelsOf(materials: readonly PriorityMaterial[]): Level[] {
  const priorities = [...new Set(materials.map((material) => material.priority))].sort(
    (a, b) => (b ?? -Infinity) - (a ?? -Infinity),
  );
  return priorities.map((priority) => ({
    priority,
    materials: materials.filter((material) => material.priority === priority),
  }));
}

/**
 * The new priorities after the material `key` of `materials` was dropped at `target`, by
 * key, only those that change (see {@link MaterialPriorityView} for the rule).
 */
function droppedPriorities(
  materials: readonly PriorityMaterial[],
  key: string,
  target: Drop,
): Map<string, number> {
  const moved = materials.find((material) => material.key === key);
  if (moved === undefined) {
    return new Map();
  }
  if ("level" in target) {
    return target.level === moved.priority ? new Map() : new Map([[key, target.level]]);
  }
  const others = materials.filter(
    (material): material is PriorityMaterial & { priority: number } =>
      material !== moved && material.priority !== null,
  );
  const { above, below } = target;
  // The neighbours without the moved material: its own level may be the one beside the gap.
  const priorities = others.map(({ priority }) => priority);
  const high = Math.min(
    HIGHEST + 1,
    ...priorities.filter((priority) => above !== null && priority >= above),
  );
  const low = Math.max(
    LOWEST - 1,
    ...priorities.filter((priority) => below !== null && priority <= below),
  );
  const old = moved.priority;
  if (old !== null && low < old && old < high) {
    return new Map();
  }
  if (high - low > 1) {
    return new Map([[key, Math.floor((low + high) / 2)]]);
  }
  // No number free: the neighbours make room in the direction of the drag; the moved
  // material takes the number of the first of them.
  const upwards = old === null || old <= low;
  const room = upwards
    ? (shifted(others, high, 1) ?? shifted(others, low, -1))
    : (shifted(others, low, -1) ?? shifted(others, high, 1));
  if (room === null) {
    return new Map();
  }
  return new Map([...room.priorities, [key, room.from]]);
}

/**
 * The materials of `others` from the priority `from` on in the direction of `step` (1 up,
 * -1 down), each moved on by `step`, up to the first free number; `null` if there is none
 * between 0 and 999.
 */
function shifted(
  others: readonly (PriorityMaterial & { priority: number })[],
  from: number,
  step: 1 | -1,
): { from: number; priorities: Map<string, number> } | null {
  let free = from;
  while (others.some(({ priority }) => priority === free)) {
    free += step;
  }
  if (free < LOWEST || free > HIGHEST) {
    return null;
  }
  const moving = others.filter(({ priority }) =>
    step > 0 ? priority >= from && priority < free : priority <= from && priority > free,
  );
  return {
    from,
    priorities: new Map(moving.map(({ key, priority }) => [key, priority + step])),
  };
}
