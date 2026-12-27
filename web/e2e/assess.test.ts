import { expect, test } from "@playwright/test";
import input from "../../fixtures/assess/default-web/input.json" with { type: "json" };
import output from "../../fixtures/assess/default-web/output.json" with { type: "json" };

test.describe("main", () => {
  test.describe("URL の # の後ろの Spec と seed から、Worker の中の Wasm が所見を作り、画面に出す", () => {
    test("同値分割: fixtures/assess/default-web の Spec と seed → 根拠が空の所見が 1 つもなく、output.json と同じ文字列", async ({
      page,
    }) => {
      expect(output.value).toHaveLength(6);
      expect(
        output.value.filter(({ evidence }) => evidence.length === 0),
      ).toEqual([]);
      const spec = encodeURIComponent(JSON.stringify(input.spec));
      await page.goto(`/#spec=${spec}&seed=${String(input.seed)}`);
      // 6 つの場面を走らせる。テストの上限の 30 秒より手前まで待つ。
      await expect(page.locator("output")).toHaveText(JSON.stringify(output), {
        timeout: 20_000,
      });
    });
  });
});
