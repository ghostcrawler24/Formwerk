import { useEffect, useState } from "react";

import type { CompareScene, ModelBranch } from "../backend/BackendClient";
import { useLayoutContract } from "../layout/contract";
import { CHANGES_PANEL } from "./ChangesPanel";
import { CompareChoice } from "./CompareChoice";
import { compareCaption, type Compared, type ViewCompare } from "./CompareMode";
import { CompareSwitch } from "./CompareSwitch";
import { NotesSwitch } from "./NotesPanel";

/**
 * The parts of the head of a view ({@link ViewHead}) for the Compare Mode, the same in every
 * view (#386, #390, #394): the switch *Vergleich* of `compare` with what it compares; while it
 * is on, the choice of the base among `branches` and the commits (see {@link CompareChoice}),
 * „Geändert violett“ and the button „Notizblock“ (#396). Switched on, the panel „Änderungen“
 * comes into sight, once its registration is there.
 */
export function CompareHead({
  compare,
  branches,
}: {
  compare: ViewCompare<Pick<CompareScene, "baseCommitId"> & Compared>;
  /** The branches the head offers as the base. */
  branches: readonly ModelBranch[];
}) {
  const contract = useLayoutContract();
  const { on, comparison, settings, onChange, onSettingsChange } = compare;
  const [switchedOn, setSwitchedOn] = useState(false);
  useEffect(() => {
    if (switchedOn && on) {
      setSwitchedOn(false);
      contract.showPanel(CHANGES_PANEL);
    }
  }, [switchedOn, on, contract]);
  return (
    <>
      <CompareSwitch
        on={on}
        caption={on ? compareCaption(comparison) : null}
        onToggle={() => {
          setSwitchedOn(!on);
          onChange(!on);
        }}
      >
        <CompareChoice
          settings={settings}
          onChange={onSettingsChange}
          branches={branches}
          reload={comparison}
        />
      </CompareSwitch>
      {on && <NotesSwitch />}
    </>
  );
}
