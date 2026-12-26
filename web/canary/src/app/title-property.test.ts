import { fc, test } from "@fast-check/vitest";
import { describe, expect } from "vitest";

describe("f", () => {
  describe("仕様", () => {
    test.prop([fc.integer()])("works", (n) => {
      expect(n).toBe(n);
    });
  });
});
