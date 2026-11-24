import { describe, expect, it } from "vitest";
import { MockIdRandom, branchIdScheme, idForm, nextBranchId } from "../src/backend/mock/Ids";

// The ID-Schema of the mock (#454, ADR 0019) follows the kernel: with the same fixed sequence
// it gives out the same Branch IDs as `crates/project-kernel/tests/id_scheme.rs`.

describe("Branch IDs of the mock", () => {
  it("gives out the Branch IDs of the kernel for the fixed sequence of seed 1", () => {
    const scheme = branchIdScheme("DV", MockIdRandom.seeded(1));
    const taken = new Set<string>();

    expect(nextBranchId("wall", scheme!, taken)).toBe("wall~DV-m23ynw");
    expect(nextBranchId("wall", scheme!, taken)).toBe("wall~DV-02smkj");
  });

  it("draws the random part again when the ID is taken", () => {
    const scheme = branchIdScheme("DV", MockIdRandom.seeded(1));

    expect(nextBranchId("wall", scheme!, new Set(["wall~DV-m23ynw"]))).toBe("wall~DV-02smkj");
  });

  it("has no scheme for a Branch Code of another form", () => {
    expect(branchIdScheme("dv", MockIdRandom.seeded(1))).toBeNull();
  });
});

describe("Forms of IDs in the mock", () => {
  it("tells a Main ID and a Branch ID apart", () => {
    expect(idForm("wall-015")).toEqual({ kind: "main", prefix: "wall", number: 15 });
    expect(idForm("wall~DV-7f3k9q")).toEqual({
      kind: "branch",
      prefix: "wall",
      code: "DV",
      random: "7f3k9q",
    });
  });

  it("recognises IDs of neither form", () => {
    for (const id of [
      "wall~dv-7f3k9q",
      "wall~DV-7f3k",
      "wall~-7f3k9q",
      "wall~DV-7f3k9i",
      "wall~1V-7f3k9q",
      "wall~DVXYZ-7f3k9q",
      "~DV-7f3k9q",
      "storey-ground",
    ]) {
      expect(idForm(id), id).toBeNull();
    }
  });
});
