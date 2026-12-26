import { fc, test } from "@fast-check/vitest";
import { describe, expect } from "vitest";

describe("f", () => {
  describe("成り立たない性質は、使った seed を報告する", () => {
    test.prop([fc.integer()])("性質: 任意の整数 → 0", (value) => {
      expect(value).toBe(0);
    });
  });
});
