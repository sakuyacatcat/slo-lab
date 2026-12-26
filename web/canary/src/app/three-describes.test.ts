import { describe, expect, it } from "vitest";

describe("f", () => {
  describe("仕様", () => {
    describe("余分な層", () => {
      it("同値分割: 1 → 1", () => {
        expect(1).toBe(1);
      });
    });
  });
});
