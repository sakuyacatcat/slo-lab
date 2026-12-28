import AxeBuilder from "@axe-core/playwright";
import { type Page, expect, test } from "@playwright/test";

const AVAILABILITY = "Availability 99.95% (30 日)";
const COMPLETION = "Completion 06:00 までに完了";
const STRUCTURE = "受理した仕事を障害で失わない構造";
const OVER = "場面の障害の回数が、検査する障害の回数の上限を超えている。";
const STALE = "入力を直すまで、前の構成の結果を出している";

function requirement(page: Page, name: string) {
  return page.getByRole("article", { name, exact: true });
}

/** エンジンの答えが出て、画面が落ち着くまで待つ。 */
async function settled(page: Page) {
  await expect(page.getByText("計算している")).toBeHidden({ timeout: 20_000 });
}

/** 場面の編集欄を開く見出し。閉じていても、まとめの 1 行が見える。 */
function header(page: Page) {
  return page.getByRole("button", { name: /場面と障害/ });
}

/** 閉じていても見える、場面と上限のまとめ。 */
function summary(page: Page) {
  return page.getByText(/場面を走らせる。/);
}

function scene(page: Page, number: number) {
  return page.getByRole("group", {
    name: `場面 ${String(number)}`,
    exact: true,
  });
}

function fault(page: Page, sceneNumber: number, number: number) {
  return page.getByRole("group", {
    name: `場面 ${String(sceneNumber)}の障害 ${String(number)}`,
    exact: true,
  });
}

/** 上限の入力欄。 */
function bound(page: Page, label: string) {
  return page
    .getByRole("group", { name: "検査する障害の回数の上限" })
    .getByLabel(label);
}

async function choose(
  page: Page,
  field: ReturnType<Page["getByLabel"]>,
  option: string,
) {
  await field.click();
  await page.getByRole("option", { name: option, exact: true }).click();
}

async function openWeb(page: Page) {
  await page.goto("/");
  await expect(requirement(page, AVAILABILITY)).toBeVisible({
    timeout: 20_000,
  });
  await settled(page);
  await header(page).click();
}

async function openBatch(page: Page) {
  await page.goto("/");
  await page.getByRole("button", { name: "batch", exact: true }).click();
  await expect(requirement(page, COMPLETION)).toBeVisible({ timeout: 20_000 });
  await settled(page);
  await header(page).click();
}

async function expand(page: Page, name: string) {
  await requirement(page, name).getByRole("button").first().click();
}

test.describe("main", () => {
  test.describe("場面を足したり消したりすると、その場面で所見を出す", () => {
    test("状態遷移: Web で場面を足し、30 秒の DB の障害を入れ、開き直す → 7 場面になり、根拠にその場面が並ぶ。開き直しても同じ", async ({
      page,
    }) => {
      await openWeb(page);
      await expect(summary(page)).toContainText(
        "6 場面を走らせる。検査する障害は、App の停止 1 回、DB の障害 1 回まで。",
      );
      await page.getByRole("button", { name: "場面を足す" }).click();
      await expect(summary(page)).toContainText("7 場面を走らせる。");
      const availability = requirement(page, AVAILABILITY);
      await expect(availability).toContainText("7 場面のうち", {
        timeout: 20_000,
      });
      await page.getByRole("button", { name: "障害を足す (場面 7)" }).click();
      const added = fault(page, 7, 1);
      await choose(page, added.getByLabel("障害の種類"), "DB の障害");
      await added.getByLabel("障害の時刻 (秒)").fill("30");
      await expand(page, AVAILABILITY);
      await expect(availability).toContainText(
        "ピーク 300 件/秒、30 秒に DB の障害",
        { timeout: 20_000 },
      );
      await settled(page);
      await page.reload();
      await expect(availability).toBeVisible({ timeout: 20_000 });
      await expect(summary(page)).toContainText("7 場面を走らせる。");
      await header(page).click();
      await expect(fault(page, 7, 1).getByLabel("障害の時刻 (秒)")).toHaveValue(
        "30",
      );
    });

    test("状態遷移: Web で場面を 1 つ消す → 5 場面になり、根拠も 5 場面になる", async ({
      page,
    }) => {
      await openWeb(page);
      await page.getByRole("button", { name: "場面を消す (場面 6)" }).click();
      await expect(summary(page)).toContainText("5 場面を走らせる。");
      await expect(scene(page, 6)).toHaveCount(0);
      await expect(requirement(page, AVAILABILITY)).toContainText(
        "5 場面のうち",
        { timeout: 20_000 },
      );
    });

    test("状態遷移: Web の場面 2 の障害を消す → 「障害なし」になり、障害の場面が 1 つ減って、Availability の根拠の障害の場面は 3 つになる", async ({
      page,
    }) => {
      await openWeb(page);
      await expect(fault(page, 2, 1)).toBeVisible();
      await page
        .getByRole("button", { name: "障害を消す (場面 2の障害 1)" })
        .click();
      await expect(fault(page, 2, 1)).toHaveCount(0);
      await expect(scene(page, 2)).toContainText("障害なし");
      await expect(scene(page, 3)).not.toContainText("障害なし");
      await settled(page);
      await expand(page, AVAILABILITY);
      const rows = requirement(page, AVAILABILITY).getByRole("row");
      await expect(rows.filter({ hasText: "秒に" })).toHaveCount(3, {
        timeout: 20_000,
      });
      await expect(rows.filter({ hasText: "障害なし" })).toHaveCount(3);
    });

    test("同値分割: batch で、停止を試す場面を、600 秒の停止に変える → 根拠の場面が「600 秒に Worker 1 台停止」になり、URL の入力に場面が入る", async ({
      page,
    }) => {
      await openBatch(page);
      await expect(summary(page)).toContainText(
        "2 場面を走らせる。検査する障害は、Worker の停止 1 回、Storage の障害 0 回まで。",
      );
      const swept = fault(page, 2, 1);
      await expect(swept.getByLabel("試す時刻の数 (通り)")).toHaveValue("8");
      await choose(
        page,
        swept.getByLabel("時刻の決め方"),
        "決めた時刻に起こす",
      );
      await swept.getByLabel("障害の時刻 (秒)").fill("600");
      await expand(page, COMPLETION);
      await expect(requirement(page, COMPLETION)).toContainText(
        "全量 1,000 件、600 秒に Worker 1 台停止",
        { timeout: 20_000 },
      );
      await expect(page).toHaveURL(
        /#batch=.*%22kind%22%3A%22at%22%2C%22time%22%3A600/,
      );
    });
  });

  test.describe("場面の誤りを、その場面の下に出す", () => {
    test("状態遷移: Web の場面 2 に停止をもう 1 つ足し、上限を 2 回にする → 場面の下に上限の誤りが出て、前の結果のまま。上限を上げると消えて、検査する状態が増える", async ({
      page,
    }) => {
      await openWeb(page);
      const structure = requirement(page, STRUCTURE);
      await expect(structure).toContainText("検査: 459 状態");
      await page.getByRole("button", { name: "障害を足す (場面 2)" }).click();
      await expect(scene(page, 2)).toContainText(OVER, { timeout: 20_000 });
      await expect(page.getByText(STALE)).toBeVisible();
      // 場所のある誤りは、上の知らせには出さない。
      await expect(page.getByText("この構成は検証を通らない")).toHaveCount(0);
      await bound(page, "App の停止 (回)").fill("2");
      await expect(page.getByText(OVER)).toHaveCount(0, { timeout: 20_000 });
      await expect(structure).not.toContainText("検査: 459 状態", {
        timeout: 20_000,
      });
      await expect(page.getByText(STALE)).toHaveCount(0);
      await expect(summary(page)).toContainText("App の停止 2 回");
    });

    test("デシジョンテーブル: 障害の時刻を空にする、負の数にする → 「数を書く。」、範囲の外の文が、その欄の下に出る", async ({
      page,
    }) => {
      await openWeb(page);
      const time = fault(page, 2, 1).getByLabel("障害の時刻 (秒)");
      await time.fill("");
      await expect(fault(page, 2, 1)).toContainText("数を書く。");
      await expect(page.getByText(STALE)).toBeVisible();
      await time.fill("-1");
      await expect(fault(page, 2, 1)).toContainText(
        "受け入れられる範囲の外にある。",
        { timeout: 20_000 },
      );
      await expect(fault(page, 3, 1)).not.toContainText("範囲の外");
    });

    test("同値分割: 誤りのある場面を残して、編集欄を閉じようとする → 開いたままで、誤りが見える", async ({
      page,
    }) => {
      await openWeb(page);
      await bound(page, "DB の障害 (回)").fill("");
      await expect(
        page.getByRole("group", { name: "検査する障害の回数の上限" }),
      ).toContainText("数を書く。");
      await header(page).click();
      await expect(bound(page, "DB の障害 (回)")).toBeVisible();
      // 閉じる操作は覚えている。誤りを直すと、閉じる。
      await bound(page, "DB の障害 (回)").fill("1");
      await expect(bound(page, "DB の障害 (回)")).toBeHidden();
    });

    test("同値分割: Web の場面をすべて消す → 上の知らせに「SLO を測る場面がない。」と出る", async ({
      page,
    }) => {
      await openWeb(page);
      for (const number of [6, 5, 4, 3, 2, 1]) {
        await page
          .getByRole("button", { name: `場面を消す (場面 ${String(number)})` })
          .click();
      }
      await expect(summary(page)).toContainText("0 場面を走らせる。");
      await expect(page.getByText("この構成は検証を通らない")).toBeVisible({
        timeout: 20_000,
      });
      await expect(page.getByText("SLO を測る場面がない。")).toBeVisible();
      await expect(page.getByText(STALE)).toBeVisible();
    });

    test("同値分割: batch の場面に Storage の障害を足し、上限を 1 回にする → 上限の誤りが出て、上限を上げると、その場面の根拠が並ぶ", async ({
      page,
    }) => {
      await openBatch(page);
      await page.getByRole("button", { name: "障害を足す (場面 1)" }).click();
      const added = fault(page, 1, 1);
      await choose(page, added.getByLabel("障害の種類"), "Storage の障害");
      await expect(scene(page, 1)).toContainText(OVER, { timeout: 20_000 });
      await bound(page, "Storage の障害 (回)").fill("1");
      await expect(page.getByText(OVER)).toHaveCount(0, { timeout: 20_000 });
      await expand(page, COMPLETION);
      await expect(requirement(page, COMPLETION)).toContainText(
        "全量 1,000 件、60 秒に Storage の障害",
        { timeout: 20_000 },
      );
    });
  });

  test.describe("基準と場面が違えば、閉じていても分かる", () => {
    test("状態遷移: 基準にしてから場面を 1 つ消し、足して元に戻す → まとめに「基準と違う (基準は 6 場面)」と出る。同じ場面に戻すと消える", async ({
      page,
    }) => {
      await openWeb(page);
      await page
        .getByRole("button", { name: "いまの構成を基準にする" })
        .click();
      await expect(summary(page)).not.toContainText("基準と違う");
      await page.getByRole("button", { name: "場面を消す (場面 6)" }).click();
      await expect(summary(page)).toContainText(
        "5 場面を走らせる。検査する障害は、App の停止 1 回、DB の障害 1 回まで。 基準と違う (基準は 6 場面)。",
      );
      // 消した場面は、ピークの到着率で、60 秒に DB の障害だった。
      await page.getByRole("button", { name: "場面を足す" }).click();
      await page.getByRole("button", { name: "障害を足す (場面 6)" }).click();
      await choose(
        page,
        fault(page, 6, 1).getByLabel("障害の種類"),
        "DB の障害",
      );
      await expect(summary(page)).not.toContainText("基準と違う");
    });
  });

  test.describe("開いた編集欄も、アクセシビリティの検査を通る", () => {
    test("デシジョンテーブル: Web、batch の編集欄を開く → どちらも axe の違反が 0", async ({
      page,
    }) => {
      await openWeb(page);
      expect((await new AxeBuilder({ page }).analyze()).violations).toEqual([]);
      await page.getByRole("button", { name: "batch", exact: true }).click();
      await expect(requirement(page, COMPLETION)).toBeVisible({
        timeout: 20_000,
      });
      await settled(page);
      await expect(fault(page, 2, 1)).toBeVisible();
      expect((await new AxeBuilder({ page }).analyze()).violations).toEqual([]);
    });
  });

  test.describe("閉じた編集欄は、画面に収まる", () => {
    test.use({ viewport: { width: 1440, height: 900 } });

    test("デシジョンテーブル: 幅 1440、高さ 900 で Web、batch を開いた直後 → 編集欄のまとめが、画面の中にある", async ({
      page,
    }) => {
      await page.goto("/");
      await expect(requirement(page, AVAILABILITY)).toBeVisible({
        timeout: 20_000,
      });
      await expect(page.getByText("6 場面を走らせる")).toBeInViewport({
        ratio: 1,
      });
      await page.getByRole("button", { name: "batch", exact: true }).click();
      await expect(requirement(page, COMPLETION)).toBeVisible({
        timeout: 20_000,
      });
      await expect(page.getByText("2 場面を走らせる")).toBeInViewport({
        ratio: 1,
      });
    });
  });
});
