/* Why a stair has no layout (#603), for `StairLayout.ts`, `StairFlight.ts` and
 * `StairSpiral.ts`. */

/** Why a stair has no layout, by the names of the kernel's `StairLayoutError`. */
export type NoStairReason =
  | "walkingLine"
  | "samePoint"
  | "reversal"
  | "height"
  | "notPositive"
  | "landingTooShort"
  | "pieceTooShort"
  | "tooFewRisers"
  | "tooManyRisers"
  | "goingBeyondStepRule"
  | "noRoomForTreads"
  | "winderGoing"
  | "winderRoom"
  | "windersCross"
  | "spiralPoints"
  | "spiralRadius"
  | "spiralSteps"
  | "spiralGoing"
  | "spiralAngle";

/** No layout: the reason, and as message the end of the kernel's message after the stair. */
export class StairLayoutError extends Error {
  constructor(
    readonly reason: NoStairReason,
    message: string,
    /**
     * What the stair needs at least, for `landingTooShort`, `winderGoing`, `winderRoom` and
     * `spiralRadius` in metres, for `spiralAngle` in degrees, for `tooFewRisers` and
     * `spiralSteps` in risers; for `spiralGoing` the metres it must stay below.
     */
    readonly needed: number | null = null,
  ) {
    super(message);
  }
}
