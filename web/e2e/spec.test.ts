import { expect, test } from "@playwright/test";
import input from "../../fixtures/spec/three-errors/input.json" with { type: "json" };
import output from "../../fixtures/spec/three-errors/output.json" with { type: "json" };

test.describe("main", () => {
  test.describe("URL の # の後ろの Spec を Worker の中の Wasm で検証し、応答を画面に出す", () => {
    test("同値分割: fixtures/spec/three-errors の Spec → 3 つの誤りがすべて場所つきで出る", async ({
      page,
    }) => {
      expect(output.error.errors).toHaveLength(3);
      const spec = encodeURIComponent(JSON.stringify(input));
      await page.goto(`/#spec=${spec}`);
      await expect(page.locator("output")).toHaveText(JSON.stringify(output));
    });
  });
});
