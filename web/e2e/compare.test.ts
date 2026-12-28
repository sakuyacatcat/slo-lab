import AxeBuilder from "@axe-core/playwright";
import { type Locator, type Page, expect, test } from "@playwright/test";

const AVAILABILITY = "Availability 99.95% (30 日)";
const COMPLETION = "Completion 06:00 までに完了";
const DIFFERS = "基準と違う: 満たす → 満たさない";
const COMPARING = "基準と比べている。違う入力の下には、基準の値が出る。";
const PIN = "いまの構成を基準にする";
const UNPIN = "基準を外す";

function requirement(page: Page, name: string) {
  return page.getByRole("article", { name, exact: true });
}

/** 要求の行で、いま見えている判定。閉じている根拠の中は入らない。 */
function verdicts(row: Locator, verdict: string) {
  return row.getByText(verdict, { exact: true }).filter({ visible: true });
}

/** エンジンの答えが出て、画面が落ち着くまで待つ。 */
async function settled(page: Page) {
  await expect(page.getByText("計算している")).toBeHidden({ timeout: 20_000 });
}

/** 既定の Web の構成を開き、所見が出てから、それを基準にする。 */
async function pinDefault(page: Page) {
  await page.goto("/");
  await expect(requirement(page, AVAILABILITY)).toBeVisible({
    timeout: 20_000,
  });
  await settled(page);
  await page.getByRole("button", { name: PIN }).click();
  await expect(page.getByText(COMPARING)).toBeVisible();
}

/** 送信回数の上限を選ぶ。 */
async function attempts(page: Page, option: string) {
  await page.getByLabel("送信回数の上限").click();
  await page.getByRole("option", { name: option }).click();
}

test.describe("main", () => {
  test.describe("いまの構成を基準にすると、要求ごとに基準といまの判定を並べる", () => {
    test("同値分割: 既定の構成を基準にした直後 → どの要求も基準といまが並び、違いの印も、入力の下の基準の値もなく、URL に基準が入る", async ({
      page,
    }) => {
      await pinDefault(page);
      await expect(page.getByRole("article")).toHaveCount(6);
      for (const row of await page.getByRole("article").all()) {
        await expect(row.getByText("基準", { exact: true })).toBeVisible();
        await expect(row.getByText("いま", { exact: true })).toBeVisible();
        // 閉じている根拠の中の判定は数えない。
        await expect(verdicts(row, "満たす")).toHaveCount(2);
      }
      await expect(page.getByText(/基準と違う/)).toHaveCount(0);
      await expect(page.getByText(/^基準は /)).toHaveCount(0);
      await expect(page.getByRole("button", { name: UNPIN })).toBeVisible();
      expect(page.url()).toMatch(/#spec=%7B.*&base=%7B/);
    });

    test("状態遷移: 基準のあと送信回数を 3 回にし、2 回に戻す → Availability だけに基準との違いが出て、入力の下に基準の値が出る。戻すと消える", async ({
      page,
    }) => {
      await pinDefault(page);
      await attempts(page, "3 回");
      const availability = requirement(page, AVAILABILITY);
      await expect(availability).toContainText(DIFFERS, { timeout: 20_000 });
      await expect(verdicts(availability, "満たす")).toHaveCount(1);
      await expect(verdicts(availability, "満たさない")).toHaveCount(1);
      await expect(page.getByText(/基準と違う/)).toHaveCount(1);
      await expect(page.getByText("基準は 2 回")).toBeVisible();
      await expect(page.getByText(/^基準は /)).toHaveCount(1);
      // 直前は「満たさない」だった。基準は「満たす」なので、2 回に戻すと違いは消える。
      await attempts(page, "2 回");
      await expect(page.getByText(/基準と違う/)).toHaveCount(0, {
        timeout: 20_000,
      });
      await expect(page.getByText(/^基準は /)).toHaveCount(0);
    });

    test("同値分割: App を 3 台にして冪等を外す → 数の欄と切り替えの下に、それぞれ基準の値が出る", async ({
      page,
    }) => {
      await pinDefault(page);
      await page.getByLabel("App の台数").fill("3");
      await page.getByText("冪等にする").click();
      await expect(page.getByText("基準は 5")).toBeVisible();
      await expect(page.getByText("基準は入")).toBeVisible();
      await expect(requirement(page, "二重書き込み禁止")).toContainText(
        DIFFERS,
        { timeout: 20_000 },
      );
    });

    test("同値分割: 違いのある要求を開き、「基準の根拠」を開く → いまの根拠の下に、基準の根拠が出る", async ({
      page,
    }) => {
      await pinDefault(page);
      await attempts(page, "3 回");
      const availability = requirement(page, AVAILABILITY);
      await expect(availability).toContainText(DIFFERS, { timeout: 20_000 });
      await availability.getByRole("button").first().click();
      await expect(availability).toContainText("600 秒観測しても回復しない");
      // 基準では、ピークの DB の障害は回数で答えていた。
      await expect(availability.getByText(/期間に 9 回まで/)).toBeHidden();
      await availability.getByRole("button", { name: "基準の根拠" }).click();
      await expect(availability.getByText(/期間に 9 回まで/)).toBeVisible();
    });
  });

  test.describe("基準は URL に入り、開き直しても同じ比較になる", () => {
    test("同値分割: 基準と違う構成の URL を、別のページで開く → 同じ違いの印と、同じ基準の値", async ({
      page,
      context,
    }) => {
      await pinDefault(page);
      await attempts(page, "3 回");
      await expect(requirement(page, AVAILABILITY)).toContainText(DIFFERS, {
        timeout: 20_000,
      });
      await settled(page);
      const other = await context.newPage();
      await other.goto(page.url());
      await expect(requirement(other, AVAILABILITY)).toContainText(DIFFERS, {
        timeout: 30_000,
      });
      await expect(other.getByText("基準は 2 回")).toBeVisible();
      await expect(other.getByText(/基準と違う/)).toHaveCount(1);
      await expect(other.getByText(COMPARING)).toBeVisible();
      expect(other.url()).toBe(page.url());
    });

    test("同値分割: JSON でない基準を base= に置いた URL → 基準なしで開き、読めなかったと知らせる", async ({
      page,
    }) => {
      await pinDefault(page);
      const [current] = page.url().split("&base=");
      await page.goto("about:blank");
      await page.goto(`${current ?? ""}&base=%7B`);
      await expect(
        page.getByText(
          "URL の基準の構成を読めなかった。基準なしで開いている。",
        ),
      ).toBeVisible({ timeout: 20_000 });
      await expect(requirement(page, AVAILABILITY)).toBeVisible();
      await expect(page.getByText(COMPARING)).toHaveCount(0);
    });
  });

  test.describe("基準を外す、テンプレートを変える、入力に誤りがある", () => {
    test("状態遷移: 基準を外す → 基準の判定と比較の知らせが消え、URL から基準が消える", async ({
      page,
    }) => {
      await pinDefault(page);
      await page.getByRole("button", { name: UNPIN }).click();
      await expect(page.getByText(COMPARING)).toHaveCount(0);
      await expect(page.getByText("基準", { exact: true })).toHaveCount(0);
      await expect(page.getByRole("button", { name: UNPIN })).toHaveCount(0);
      expect(page.url()).not.toContain("&base=");
    });

    test("状態遷移: 基準があるときに batch を選ぶ → 基準が外れる", async ({
      page,
    }) => {
      await pinDefault(page);
      await page.getByRole("button", { name: "batch", exact: true }).click();
      await expect(requirement(page, COMPLETION)).toBeVisible({
        timeout: 20_000,
      });
      await expect(page.getByText(COMPARING)).toHaveCount(0);
      await expect(page.getByRole("button", { name: UNPIN })).toHaveCount(0);
    });

    test("デシジョンテーブル: App を 0 台にする、5 台に戻す → 誤りがあるあいだは基準にできず、直すとできる", async ({
      page,
    }) => {
      await page.goto("/");
      await expect(requirement(page, AVAILABILITY)).toBeVisible({
        timeout: 20_000,
      });
      await settled(page);
      const pin = page.getByRole("button", { name: PIN });
      await expect(pin).toBeEnabled();
      await page.getByLabel("App の台数").fill("0");
      await expect(page.getByText("0 は書けない。")).toBeVisible({
        timeout: 20_000,
      });
      await expect(pin).toBeDisabled();
      await page.getByLabel("App の台数").fill("5");
      await expect(pin).toBeEnabled({ timeout: 20_000 });
    });
  });

  test.describe("batch でも、基準と比べる", () => {
    test("同値分割: batch を基準にして checkpoint を外す → Completion に基準との違いが出て、切り替えの下に「基準は入」と出る。URL に基準の入力が入る", async ({
      page,
    }) => {
      await page.goto("/");
      await expect(requirement(page, AVAILABILITY)).toBeVisible({
        timeout: 20_000,
      });
      await page.getByRole("button", { name: "batch", exact: true }).click();
      const completion = requirement(page, COMPLETION);
      await expect(completion).toBeVisible({ timeout: 20_000 });
      await settled(page);
      await page.getByRole("button", { name: PIN }).click();
      await page.getByText("checkpoint から再開する").click();
      await expect(completion).toContainText(DIFFERS, { timeout: 20_000 });
      await expect(page.getByText("基準は入")).toBeVisible();
      await expect(page.getByText(/基準と違う/)).toHaveCount(1);
      expect(page.url()).toMatch(
        /#batch=%7B.*checkpoint_interval%22%3Anull.*&basebatch=%7B.*checkpoint_interval%22%3A1000/,
      );
    });
  });

  test.describe("基準と比べている画面も、アクセシビリティの検査を通る", () => {
    test.use({ viewport: { width: 1440, height: 900 } });

    test("同値分割: 幅 1440、高さ 900 の画面で、基準と違う構成にした直後 → 最後の入力欄、構成図、最後の要求が、どれも画面の中にある", async ({
      page,
    }) => {
      await pinDefault(page);
      await attempts(page, "3 回");
      await expect(requirement(page, AVAILABILITY)).toContainText(DIFFERS, {
        timeout: 20_000,
      });
      for (const part of [
        page.getByLabel("Latency の目標 (%)"),
        page.getByRole("img", { name: /いまの構成/ }),
        requirement(page, "Latency 300 ms 以内が 99%"),
      ]) {
        await expect(part).toBeInViewport({ ratio: 1 });
      }
    });

    test("同値分割: 違いのある要求と、基準の根拠を開いた画面 → axe の違反が 0 件", async ({
      page,
    }) => {
      await pinDefault(page);
      await attempts(page, "3 回");
      const availability = requirement(page, AVAILABILITY);
      await expect(availability).toContainText(DIFFERS, { timeout: 20_000 });
      await availability.getByRole("button").first().click();
      await availability.getByRole("button", { name: "基準の根拠" }).click();
      await settled(page);
      const { violations } = await new AxeBuilder({ page }).analyze();
      expect(
        violations.map(({ id, nodes }) => `${id}: ${String(nodes.length)}`),
      ).toEqual([]);
    });
  });
});
