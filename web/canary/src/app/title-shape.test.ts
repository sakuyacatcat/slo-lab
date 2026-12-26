import { test } from "@fast-check/vitest";
import { describe, expect, it } from "vitest";

describe("f", () => {
  describe("仕様", () => {
    it("works", () => {
      expect(1).toBe(1);
    });
    test("works too", () => {
      expect(1).toBe(1);
    });
  });
});
