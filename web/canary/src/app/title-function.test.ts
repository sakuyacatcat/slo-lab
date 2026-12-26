import { describe, expect, it } from "vitest";

describe("関数名ではない", () => {
  describe("仕様", () => {
    it("同値分割: 1 → 1", () => {
      expect(1).toBe(1);
    });
  });
});
