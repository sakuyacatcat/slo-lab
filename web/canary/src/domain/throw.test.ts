import { describe, expect, it } from "vitest";

describe("f", () => {
  describe("domain のテストも throw しない", () => {
    it("同値分割: 1 → 1", () => {
      expect(1).toBe(1);
      throw new Error("canary");
    });
  });
});
