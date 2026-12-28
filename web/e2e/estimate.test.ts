import AxeBuilder from "@axe-core/playwright";
import { type Page, expect, test } from "@playwright/test";

const AVAILABILITY = "Availability 99.95% (30 日)";
const COMPLETION = "Completion 06:00 までに完了";
const ESTIMATE = "頻度から Availability を見積もる";
const BATCH_ESTIMATE = "頻度から、期限に間に合う割合を見積もる";
const WITHIN = "6 場面のうち 0 場面が満たさない、見積もりは予算に入る";
const OVER = "6 場面のうち 0 場面が満たさない、見積もりは予算を超える";

function requirement(page: Page, name: string) {
  return page.getByRole("article", { name, exact: true });
}

/** エンジンの答えが出て、画面が落ち着くまで待つ。 */
async function settled(page: Page) {
  await expect(page.getByText("計算している")).toBeHidden({ timeout: 20_000 });
}

/** 閉じていても見える、場面と上限と頻度のまとめ。 */
function summary(page: Page) {
  return page.getByText(/場面を走らせる。/);
}

/** 障害の頻度の入力欄。 */
function rate(page: Page, label: string) {
  return page.getByRole("group", { name: "障害の頻度" }).getByLabel(label);
}

/** Availability の根拠の中の、見積もりの表。 */
function estimates(page: Page) {
  return page.getByRole("table", { name: "障害の頻度からの見積もり" });
}

/** 既定の Web の構成を開き、場面の編集欄を開いて、頻度から見積もるを入れる。 */
async function estimating(page: Page) {
  await page.goto("/");
  await expect(requirement(page, AVAILABILITY)).toBeVisible({
    timeout: 20_000,
  });
  await settled(page);
  await page.getByRole("button", { name: /場面と障害/ }).click();
  await page.getByText(ESTIMATE).click();
  await expect(requirement(page, AVAILABILITY)).toContainText(WITHIN, {
    timeout: 20_000,
  });
}

async function expand(page: Page, name: string) {
  await requirement(page, name).getByRole("button").first().click();
}

test.describe("main", () => {
  test.describe("障害の頻度を入れると、期間の失敗を見積もって、Availability の判定に入れる", () => {
    test("同値分割: 見積もるを入れる (App の停止 年 12 回、DB の障害 年 1 回) → 負荷ごとの見積もりが根拠に並び、判定は満たすのまま。仮定と、URL の頻度も出る", async ({
      page,
    }) => {
      await page.goto("/");
      const availability = requirement(page, AVAILABILITY);
      await expect(availability).toContainText(
        "計算、シミュレーション: 6 場面のうち 0 場面が満たさない",
        { timeout: 20_000 },
      );
      await expect(page).not.toHaveURL(/faults_per_year/);
      await settled(page);
      await page.getByRole("button", { name: /場面と障害/ }).click();
      await expect(rate(page, "DB の障害 (回/年)")).toHaveCount(0);
      await page.getByText(ESTIMATE).click();
      await expect(rate(page, "App の停止 (回/年)")).toHaveValue("12");
      await expect(rate(page, "DB の障害 (回/年)")).toHaveValue("1");
      await expect(summary(page)).toContainText(
        "見積もる頻度は、App の停止 年 12 回、DB の障害 年 1 回。",
      );
      await expect(availability).toContainText(
        `計算、シミュレーション、見積もり: ${WITHIN}`,
        { timeout: 20_000 },
      );
      await expect(
        availability.getByText("満たす", { exact: true }).first(),
      ).toBeVisible();
      await expand(page, AVAILABILITY);
      const rows = estimates(page).getByRole("row");
      // 30 日に、DB の障害は 30/365 回。ピークでは 1 回に 40,645 件を失う。
      await expect(
        rows.filter({ hasText: "通常 200 件/秒が続くとして" }),
      ).toContainText(
        "期間に 939 件を失う見込み (予算 259,200 件の 0.4%)。可用性の見込みは 99.9998%",
      );
      await expect(
        rows.filter({ hasText: "ピーク 300 件/秒が続くとして" }),
      ).toContainText(
        "期間に 3,341 件を失う見込み (予算 388,800 件の 0.9%)。可用性の見込みは 99.9996%",
      );
      await expect(availability).toContainText(
        "障害と障害のあいだに、構成が元に戻る。試していない。",
      );
      await expect(page).toHaveURL(
        /%22faults_per_year%22%3A%7B%22processor_crashes%22%3A12%2C%22store_failures%22%3A1%7D/,
      );
    });

    test("状態遷移: DB の障害を年 150 回にして、年 1 回に戻す → どの場面も満たすのまま、見積もりが予算を超えて「満たさない」に変わる。戻すと満たす", async ({
      page,
    }) => {
      await estimating(page);
      await rate(page, "DB の障害 (回/年)").fill("150");
      const availability = requirement(page, AVAILABILITY);
      await expect(availability).toContainText(
        "判定が変わった: 満たす → 満たさない",
        { timeout: 20_000 },
      );
      await expect(availability).toContainText(OVER);
      await expand(page, AVAILABILITY);
      // 30 日に 12.3 回。ピークでは 9 回までしか入らない。
      const peak = estimates(page)
        .getByRole("row")
        .filter({ hasText: "ピーク 300 件/秒が続くとして" });
      await expect(peak).toContainText("満たさない");
      await expect(peak).toContainText(
        "期間に 501,103 件を失う見込み (予算 388,800 件の 128.9%)。可用性の見込みは 99.9356%",
      );
      await expect(
        estimates(page).getByRole("row").filter({ hasText: "通常 200 件/秒" }),
      ).toContainText("予算 259,200 件の 54.3%");
      await expect(
        page
          .getByRole("table", { name: "場面ごとの観測" })
          .getByText("満たさない"),
      ).toHaveCount(0);
      await rate(page, "DB の障害 (回/年)").fill("1");
      await expect(availability).toContainText(WITHIN, { timeout: 20_000 });
    });

    test("状態遷移: 見積もるを入れた URL を開き直し、見積もるを外す → 開き直しても入のままで見積もりが出る。外すと、見積もりも URL の頻度も消える", async ({
      page,
    }) => {
      await estimating(page);
      await rate(page, "App の停止 (回/年)").fill("24");
      await expect(page).toHaveURL(/%22processor_crashes%22%3A24/, {
        timeout: 20_000,
      });
      await settled(page);
      await page.reload();
      const availability = requirement(page, AVAILABILITY);
      await expect(availability).toContainText(WITHIN, { timeout: 20_000 });
      await expect(summary(page)).toContainText("App の停止 年 24 回");
      await page.getByRole("button", { name: /場面と障害/ }).click();
      await expect(page.getByRole("switch", { name: ESTIMATE })).toBeChecked();
      await expect(rate(page, "App の停止 (回/年)")).toHaveValue("24");
      await page.getByText(ESTIMATE).click();
      await expect(availability).not.toContainText("見積もり", {
        timeout: 20_000,
      });
      await expect(summary(page)).not.toContainText("見積もる頻度");
      await expect(page).not.toHaveURL(/faults_per_year/);
      await expand(page, AVAILABILITY);
      await expect(estimates(page)).toHaveCount(0);
    });

    test("同値分割: DB の障害だけを起こす場面を 2 つとも消す → 見積もりは「1 回の影響が分からない」になり、判定できない", async ({
      page,
    }) => {
      await estimating(page);
      // 場面 6 と場面 3 が、DB の障害の場面である。
      await page.getByRole("button", { name: "場面を消す (場面 6)" }).click();
      await page.getByRole("button", { name: "場面を消す (場面 3)" }).click();
      const availability = requirement(page, AVAILABILITY);
      await expect(availability).toContainText(
        "4 場面のうち 0 場面が満たさない、見積もりは出せない",
        { timeout: 20_000 },
      );
      await expect(
        availability.getByText("判定できない", { exact: true }).first(),
      ).toBeVisible();
      await expand(page, AVAILABILITY);
      await expect(estimates(page)).toContainText(
        "頻度を入れた障害について、1 回の影響が分からない。その障害だけを起こす場面と、障害のない場面が要る",
      );
      // DB の障害の頻度を 0 にすれば、その場面は要らない。
      await rate(page, "DB の障害 (回/年)").fill("0");
      await expect(availability).toContainText(
        "4 場面のうち 0 場面が満たさない、見積もりは予算に入る",
        { timeout: 20_000 },
      );
    });
  });

  test.describe("通常とピークを、時間の割合で混ぜて、1 つの見積もりにする", () => {
    const MIX = "時間の割合で混ぜる";
    const MIXED = "時間の 10% がピーク 300 件/秒、残りが通常 200 件/秒として";

    test("状態遷移: DB の障害を年 150 回にして混ぜ、ピークを 100% にし、混ぜるを外す → ピークが 1 割なら 1 つの見積もりで「満たす」。100% なら「満たさない」。外すと 2 つに戻る", async ({
      page,
    }) => {
      await estimating(page);
      await rate(page, "DB の障害 (回/年)").fill("150");
      const availability = requirement(page, AVAILABILITY);
      await expect(availability).toContainText(OVER, { timeout: 20_000 });
      await expect(rate(page, "ピークが占める時間 (%)")).toHaveCount(0);
      await page.getByText(MIX).click();
      await expect(rate(page, "ピークが占める時間 (%)")).toHaveValue("10");
      await expect(summary(page)).toContainText("ピークは、時間の 10%。");
      await expect(availability).toContainText(WITHIN, { timeout: 20_000 });
      await expect(availability).toContainText(
        "判定が変わった: 満たさない → 満たす",
      );
      await expand(page, AVAILABILITY);
      // 通常だけなら 140,795 件、ピークだけなら 501,103 件。0.9 と 0.1 で混ぜると、176,825 件になる。
      const rows = estimates(page).getByRole("row");
      await expect(rows).toHaveCount(2);
      await expect(rows.filter({ hasText: MIXED })).toContainText(
        "期間に 176,825 件を失う見込み (予算 272,160 件の 65%)。可用性の見込みは 99.9675%",
      );
      await expect(page).toHaveURL(/%22peak_share%22%3A0\.1/);
      // ピークが 100% なら、ピークがずっと続く見積もりと同じになる。
      await rate(page, "ピークが占める時間 (%)").fill("100");
      await expect(availability).toContainText(OVER, { timeout: 20_000 });
      await expect(estimates(page)).toContainText("予算 388,800 件の 128.9%");
      await settled(page);
      await page.reload();
      await expect(availability).toContainText(OVER, { timeout: 20_000 });
      await expect(summary(page)).toContainText("ピークは、時間の 100%。");
      await page.getByRole("button", { name: /場面と障害/ }).click();
      await expect(page.getByRole("switch", { name: MIX })).toBeChecked();
      await page.getByText(MIX).click();
      await expect(page).not.toHaveURL(/peak_share/, { timeout: 20_000 });
      await expand(page, AVAILABILITY);
      await expect(estimates(page).getByRole("row")).toHaveCount(3);
      await expect(summary(page)).not.toContainText("ピークは、時間の");
    });

    test("デシジョンテーブル: ピークの割合を空にする、150% にする → 「数を書く。」、範囲の外の文が欄の下に出る", async ({
      page,
    }) => {
      await estimating(page);
      await page.getByText(MIX).click();
      const group = page.getByRole("group", { name: "障害の頻度" });
      await rate(page, "ピークが占める時間 (%)").fill("");
      await expect(group).toContainText("数を書く。");
      await rate(page, "ピークが占める時間 (%)").fill("150");
      await expect(group).toContainText("受け入れられる範囲の外にある。", {
        timeout: 20_000,
      });
      await expect(page.getByText("この構成は検証を通らない")).toHaveCount(0);
    });
  });

  test.describe("頻度の誤りを、その欄の下に出す", () => {
    test("デシジョンテーブル: 頻度を空にする、負の数にする → 「数を書く。」、範囲の外の文が欄の下に出て、前の結果のまま", async ({
      page,
    }) => {
      await estimating(page);
      const group = page.getByRole("group", { name: "障害の頻度" });
      await rate(page, "App の停止 (回/年)").fill("");
      await expect(group).toContainText("数を書く。");
      await expect(
        page.getByText("入力を直すまで、前の構成の結果を出している"),
      ).toBeVisible();
      await rate(page, "App の停止 (回/年)").fill("-1");
      await expect(group).toContainText("受け入れられる範囲の外にある。", {
        timeout: 20_000,
      });
      await expect(page.getByText("この構成は検証を通らない")).toHaveCount(0);
      // 見積もるを外すと、頻度の欄は読まない。誤りも消える。
      await page.getByText(ESTIMATE).click();
      await expect(
        page.getByText("入力を直すまで、前の構成の結果を出している"),
      ).toHaveCount(0, { timeout: 20_000 });
    });
  });

  test.describe("基準と頻度が違えば、まとめに出る", () => {
    test("同値分割: 基準にしてから見積もるを入れる → まとめに「基準と違う」と出て、Availability に場面の答えの違いが出る", async ({
      page,
    }) => {
      await page.goto("/");
      await expect(requirement(page, AVAILABILITY)).toBeVisible({
        timeout: 20_000,
      });
      await settled(page);
      await page
        .getByRole("button", { name: "いまの構成を基準にする" })
        .click();
      await page.getByRole("button", { name: /場面と障害/ }).click();
      await page.getByText(ESTIMATE).click();
      await expect(summary(page)).toContainText("基準と違う (基準は 6 場面)。");
      await expect(requirement(page, AVAILABILITY)).toContainText(WITHIN, {
        timeout: 20_000,
      });
    });
  });

  test.describe("batch で目標と頻度を入れると、期限に間に合う確率を見積もって、Completion を判定する", () => {
    /** batch を開いて checkpoint を外し、場面の編集欄を開く。Worker がどの時刻に止まっても、期限を過ぎる構成になる。 */
    async function withoutCheckpoint(page: Page) {
      await page.goto("/");
      await page.getByRole("button", { name: "batch", exact: true }).click();
      const completion = requirement(page, COMPLETION);
      await expect(completion).toBeVisible({ timeout: 20_000 });
      await settled(page);
      await page.getByText("checkpoint から再開する").click();
      await expect(completion).toContainText(
        "シミュレーション: 2 場面のうち 1 場面が満たさない",
        { timeout: 20_000 },
      );
      await page.getByRole("button", { name: /場面と障害/ }).click();
      return completion;
    }

    test("状態遷移: checkpoint のない batch で見積もるを入れ、目標を 99.9% にし、開き直す → 99.57% で「満たす」に変わり、99.9% では「満たさない」。開き直しても同じ", async ({
      page,
    }) => {
      const completion = await withoutCheckpoint(page);
      await expect(
        completion.getByText("満たさない", { exact: true }).first(),
      ).toBeVisible();
      await page.getByText(BATCH_ESTIMATE).click();
      await expect(rate(page, "間に合う実行の目標 (%)")).toHaveValue("99");
      await expect(rate(page, "Worker の停止 (回/年)")).toHaveValue("12");
      await expect(rate(page, "Storage の障害 (回/年)")).toHaveValue("0");
      // 通常とピークを混ぜる切り替えは、batch には出さない。batch の負荷は、全量の 1 つである。
      await expect(page.getByText("時間の割合で混ぜる")).toHaveCount(0);
      await expect(summary(page)).toContainText(
        "見積もる頻度は、Worker の停止 年 12 回、Storage の障害 年 0 回。目標は、99% の実行が間に合うこと。",
      );
      await expect(completion).toContainText(
        "シミュレーション、見積もり: 2 場面のうち 0 場面が満たさない、見積もりは目標を満たす",
        { timeout: 20_000 },
      );
      await expect(completion).toContainText(
        "判定が変わった: 満たさない → 満たす",
      );
      await expand(page, COMPLETION);
      // 最悪の時刻に止まると期限を過ぎる場面は、完了を見せるだけにする。
      const scenes = page.getByRole("table", { name: "場面ごとの観測" });
      await expect(
        scenes.getByRole("row").filter({ hasText: "8 通りの時刻で" }),
      ).toContainText("判定に使わない");
      await expect(
        scenes.getByRole("row").filter({ hasText: "障害なし" }),
      ).toContainText("満たす");
      await expect(estimates(page)).toContainText("全量 3 件の実行 1 回");
      await expect(estimates(page)).toContainText(
        "期限に間に合う確率は 99.57% 以上 (目標 99%)。期限までに障害が起きる見込みは 0.0075 回。その間に 2 回以上起きる実行は、間に合わないものとして数える",
      );
      await rate(page, "間に合う実行の目標 (%)").fill("99.9");
      await expect(completion).toContainText("見積もりは目標に届かない", {
        timeout: 20_000,
      });
      await expect(estimates(page)).toContainText("(目標 99.9%)");
      await expect(page).toHaveURL(
        /%22on_time%22%3A0\.999%2C%22faults_per_year%22%3A%7B%22processor_crashes%22%3A12%2C%22store_failures%22%3A0%7D/,
      );
      await settled(page);
      await page.reload();
      await expect(completion).toContainText("見積もりは目標に届かない", {
        timeout: 20_000,
      });
      await page.getByRole("button", { name: /場面と障害/ }).click();
      await expect(
        page.getByRole("switch", { name: BATCH_ESTIMATE }),
      ).toBeChecked();
      await expect(rate(page, "間に合う実行の目標 (%)")).toHaveValue("99.9");
    });

    test("状態遷移: 見積もるを入れてから外す → 判定は「満たさない」に戻り、URL から目標と頻度が消える", async ({
      page,
    }) => {
      const completion = await withoutCheckpoint(page);
      await page.getByText(BATCH_ESTIMATE).click();
      await expect(completion).toContainText("見積もりは目標を満たす", {
        timeout: 20_000,
      });
      await expect(page).toHaveURL(/on_time/);
      await page.getByText(BATCH_ESTIMATE).click();
      await expect(completion).toContainText(
        "シミュレーション: 2 場面のうち 1 場面が満たさない",
        { timeout: 20_000 },
      );
      await expect(page).not.toHaveURL(/on_time|faults_per_year/);
    });

    test("同値分割: Storage の障害にも頻度を入れる → その障害を試す場面がないので、見積もりは出せず、判定できない", async ({
      page,
    }) => {
      const completion = await withoutCheckpoint(page);
      await page.getByText(BATCH_ESTIMATE).click();
      await rate(page, "Storage の障害 (回/年)").fill("1");
      await expect(completion).toContainText("見積もりは出せない", {
        timeout: 20_000,
      });
      await expect(
        completion.getByText("判定できない", { exact: true }).first(),
      ).toBeVisible();
      await expand(page, COMPLETION);
      await expect(estimates(page)).toContainText(
        "頻度を入れた障害について、1 回の影響が分からない。その障害だけを起こす場面と、障害のない場面が要る",
      );
    });

    test("デシジョンテーブル: 目標を空にする、150% にする → 「数を書く。」、範囲の外の文が欄の下に出る", async ({
      page,
    }) => {
      await withoutCheckpoint(page);
      await page.getByText(BATCH_ESTIMATE).click();
      const group = page.getByRole("group", { name: "障害の頻度" });
      await rate(page, "間に合う実行の目標 (%)").fill("");
      await expect(group).toContainText("数を書く。");
      await rate(page, "間に合う実行の目標 (%)").fill("150");
      await expect(group).toContainText("受け入れられる範囲の外にある。", {
        timeout: 20_000,
      });
      await expect(page.getByText("この構成は検証を通らない")).toHaveCount(0);
    });
  });

  test.describe("見積もりを開いた画面も、アクセシビリティの検査を通る", () => {
    test("同値分割: 見積もるを入れて、Availability の根拠を開く → axe の違反が 0", async ({
      page,
    }) => {
      await estimating(page);
      await expand(page, AVAILABILITY);
      await expect(estimates(page)).toBeVisible();
      expect((await new AxeBuilder({ page }).analyze()).violations).toEqual([]);
    });
  });
});
