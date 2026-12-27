import { expect, test } from "@playwright/test";

const DUPLICATE = "二重書き込み禁止";
const BUDGET = 2_000_000;

test.describe("main", () => {
  test.describe("公開した URL で、手元でビルドした画面と同じように動く", () => {
    test("同値分割: 冪等を外す → 「二重書き込み禁止」が「満たさない」に変わり、開くと 6 手の反例が出る", async ({
      page,
    }) => {
      await page.goto("./");
      const duplicate = page.getByRole("article", {
        name: DUPLICATE,
        exact: true,
      });
      await expect(duplicate).toBeVisible({ timeout: 30_000 });
      await page.getByText("冪等にする").click();
      await expect(duplicate).toContainText(
        "判定が変わった: 満たす → 満たさない",
        { timeout: 30_000 },
      );
      await duplicate.getByRole("button").first().click();
      await expect(duplicate).toContainText("6. 送信 1 が DB に書き込む");
    });

    test("同値分割: ライセンスの一覧を開く → 画面のコードと Wasm に入るソフトウェアの名前がある", async ({
      request,
    }) => {
      const response = await request.get("./licenses.txt");
      expect(response.ok()).toBe(true);
      const text = await response.text();
      for (const name of [
        "react-dom",
        "@cloudscape-design/components",
        "libm",
        "serde_json",
      ]) {
        expect(text).toContain(`- ${name} `);
      }
    });
  });

  test.describe("最初の所見が出るまでに転送する量が、2 MB 以下である", () => {
    test("同値分割: 既定の構成を開く → 応答の本体の大きさの合計が 2,000,000 バイト以下", async ({
      page,
    }) => {
      const sizes: Promise<number>[] = [];
      page.on("requestfinished", (request) => {
        sizes.push(
          request
            .sizes()
            .then(
              ({ responseBodySize, responseHeadersSize }) =>
                responseBodySize + responseHeadersSize,
            ),
        );
      });
      await page.goto("./");
      await expect(
        page.getByRole("article", { name: DUPLICATE, exact: true }),
      ).toBeVisible({ timeout: 30_000 });
      const total = (await Promise.all(sizes)).reduce(
        (sum, size) => sum + size,
        0,
      );
      // Wasm は Worker が取りに行く。数に入っていることを、下限で確かめる。
      expect(sizes.length).toBeGreaterThanOrEqual(5);
      expect(total).toBeGreaterThan(400_000);
      expect(total).toBeLessThanOrEqual(BUDGET);
    });
  });
});
