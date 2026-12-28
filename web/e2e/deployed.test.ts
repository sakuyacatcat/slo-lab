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

    test("同値分割: batch を選んで checkpoint を外し、その URL を開き直す → Completion が「満たさない」に変わって最悪の障害の時刻が出て、開き直しても同じ入力欄と判定になる", async ({
      page,
    }) => {
      await page.goto("./");
      await expect(
        page.getByRole("article", { name: DUPLICATE, exact: true }),
      ).toBeVisible({ timeout: 30_000 });
      await page.getByRole("button", { name: "batch", exact: true }).click();
      const completion = page.getByRole("article", {
        name: "Completion 06:00 までに完了",
        exact: true,
      });
      await expect(completion).toBeVisible({ timeout: 30_000 });
      await page.getByText("checkpoint から再開する").click();
      await expect(completion).toContainText(
        "判定が変わった: 満たす → 満たさない",
        { timeout: 30_000 },
      );
      await completion.getByRole("button").first().click();
      await expect(completion).toContainText(
        "06:58:53 に完了。いちばん遅くなる障害の時刻は 00:30 (同じ遅さなら早いほう)",
      );
      // 入力は URL の # の後ろにある。サブパスの下でも、同じ URL で開き直せる。
      await expect(page).toHaveURL(/#batch=.*%22checkpoint_interval%22%3Anull/);
      await page.reload();
      await expect(completion).toContainText("満たさない", { timeout: 30_000 });
      await expect(page.getByLabel("checkpoint の間隔 (records)")).toHaveCount(
        0,
      );
      await expect(page.getByLabel("Worker の台数")).toHaveValue("3");
    });

    test("同値分割: 既定の構成を基準にして送信回数を 3 回にし、その URL を開き直す → Availability に基準との違いが出て、開き直しても同じ比較になる", async ({
      page,
    }) => {
      await page.goto("./");
      const availability = page.getByRole("article", {
        name: "Availability 99.95% (30 日)",
        exact: true,
      });
      await expect(availability).toBeVisible({ timeout: 30_000 });
      await expect(page.getByText("計算している")).toBeHidden({
        timeout: 30_000,
      });
      await page
        .getByRole("button", { name: "いまの構成を基準にする" })
        .click();
      await page.getByLabel("送信回数の上限").click();
      await page.getByRole("option", { name: "3 回" }).click();
      const differs = "基準と違う: 満たす → 満たさない";
      await expect(availability).toContainText(differs, { timeout: 30_000 });
      await expect(page.getByText("基準は 2 回")).toBeVisible();
      // 基準も URL の # の後ろにある。サブパスの下でも、同じ URL で開き直せる。
      await expect(page).toHaveURL(/#spec=.*&base=/);
      await page.reload();
      await expect(availability).toContainText(differs, { timeout: 30_000 });
      await expect(page.getByText("基準は 2 回")).toBeVisible();
    });

    test("同値分割: 場面の編集欄を開いて、場面を 1 つ消す → まとめが 5 場面になり、Availability の根拠も 5 場面になる", async ({
      page,
    }) => {
      await page.goto("./");
      const availability = page.getByRole("article", {
        name: "Availability 99.95% (30 日)",
        exact: true,
      });
      await expect(availability).toContainText("6 場面のうち", {
        timeout: 30_000,
      });
      await page.getByRole("button", { name: /場面と障害/ }).click();
      await page.getByRole("button", { name: "場面を消す (場面 6)" }).click();
      await expect(page.getByText(/5 場面を走らせる。/)).toBeVisible();
      await expect(availability).toContainText("5 場面のうち", {
        timeout: 30_000,
      });
    });

    test("同値分割: 場面の編集欄で、頻度から見積もるを入れる → Availability の根拠に見積もりが加わり、予算に入ると出る", async ({
      page,
    }) => {
      await page.goto("./");
      const availability = page.getByRole("article", {
        name: "Availability 99.95% (30 日)",
        exact: true,
      });
      await expect(availability).toContainText("6 場面のうち", {
        timeout: 30_000,
      });
      await page.getByRole("button", { name: /場面と障害/ }).click();
      await page.getByText("頻度から Availability を見積もる").click();
      await expect(availability).toContainText(
        "6 場面のうち 0 場面が満たさない、見積もりは予算に入る",
        { timeout: 30_000 },
      );
      await expect(page).toHaveURL(/faults_per_year/);
    });

    test("状態遷移: DB の障害を年 150 回にして、通常とピークを時間の割合で混ぜる → 見積もりは予算を超え、混ぜると予算に入る", async ({
      page,
    }) => {
      await page.goto("./");
      const availability = page.getByRole("article", {
        name: "Availability 99.95% (30 日)",
        exact: true,
      });
      await expect(availability).toContainText("6 場面のうち", {
        timeout: 30_000,
      });
      await page.getByRole("button", { name: /場面と障害/ }).click();
      await page.getByText("頻度から Availability を見積もる").click();
      await page.getByLabel("DB の障害 (回/年)", { exact: true }).fill("150");
      await expect(availability).toContainText(
        "6 場面のうち 0 場面が満たさない、見積もりは予算を超える",
        { timeout: 30_000 },
      );
      await page.getByText("時間の割合で混ぜる").click();
      await expect(availability).toContainText(
        "6 場面のうち 0 場面が満たさない、見積もりは予算に入る",
        { timeout: 30_000 },
      );
      await expect(page).toHaveURL(/peak_share/);
    });

    test("状態遷移: batch で checkpoint を外し、頻度から見積もるを入れる → Completion は「満たさない」になり、見積もりで目標を満たすに変わる", async ({
      page,
    }) => {
      await page.goto("./");
      await expect(
        page.getByRole("article", { name: DUPLICATE, exact: true }),
      ).toBeVisible({ timeout: 30_000 });
      await page.getByRole("button", { name: "batch", exact: true }).click();
      const completion = page.getByRole("article", {
        name: "Completion 06:00 までに完了",
        exact: true,
      });
      await expect(completion).toBeVisible({ timeout: 30_000 });
      await page.getByText("checkpoint から再開する").click();
      await expect(completion).toContainText(
        "2 場面のうち 1 場面が満たさない",
        { timeout: 30_000 },
      );
      await page.getByRole("button", { name: /場面と障害/ }).click();
      await page.getByText("頻度から、期限に間に合う割合を見積もる").click();
      await expect(completion).toContainText(
        "2 場面のうち 0 場面が満たさない、見積もりは目標を満たす",
        { timeout: 30_000 },
      );
      await expect(page).toHaveURL(/on_time/);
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
