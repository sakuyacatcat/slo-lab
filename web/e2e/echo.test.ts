import { expect, test } from "@playwright/test";
import output from "../../fixtures/echo/ok/output.json" with { type: "json" };

test.describe("main", () => {
  test.describe("Worker の中の Wasm が返した応答を画面に出す", () => {
    test("同値分割: fixtures/echo/ok の要求 → output.json と同じ文字列", async ({
      page,
    }) => {
      await page.goto("/");
      await expect(page.locator("output")).toHaveText(JSON.stringify(output));
    });
  });
});
