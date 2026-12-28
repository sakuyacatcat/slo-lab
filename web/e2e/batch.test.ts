import AxeBuilder from "@axe-core/playwright";
import { type Page, expect, test } from "@playwright/test";

const DUPLICATE = "二重書き込み禁止";
const COMPLETION = "Completion 06:00 までに完了";
const REQUIREMENTS = [
  DUPLICATE,
  "データ消失なし",
  "受理した仕事を障害で失わない構造",
  COMPLETION,
];
const CHANGED = "判定が変わった: 満たす → 満たさない";
const STALE = "入力を直すまで、前の構成の結果を出している";
const SWEEP = "全量 3 件、Worker 1 台停止を 8 通りの時刻で";

/** 要求 1 つの行。見出し、判定、開いた根拠を含む。 */
function requirement(page: Page, name: string) {
  return page.getByRole("article", { name, exact: true });
}

function diagram(page: Page) {
  return page.getByRole("img", { name: /いまの構成/ });
}

/** エンジンの答えが出て、画面が落ち着くまで待つ。 */
async function settled(page: Page) {
  await expect(page.getByText("計算している")).toBeHidden({ timeout: 20_000 });
}

/** 画面を開いて batch テンプレートを選び、その所見が出るまで待つ。 */
async function openBatch(page: Page) {
  await page.goto("/");
  await expect(requirement(page, DUPLICATE)).toBeVisible({ timeout: 20_000 });
  await page.getByRole("button", { name: "batch", exact: true }).click();
  await expect(requirement(page, COMPLETION)).toBeVisible({ timeout: 20_000 });
  await settled(page);
}

/** 要求の行を開いて、根拠を出す。 */
async function expand(page: Page, name: string) {
  await requirement(page, name).getByRole("button").first().click();
}

test.describe("main", () => {
  test.describe("batch を選ぶと、既定の batch の入力を開いて所見を出す", () => {
    test("同値分割: Web の画面で batch を選ぶ → 4 つの要求がどれも「満たす」で、違いの印がなく、URL に入力が入る", async ({
      page,
    }) => {
      await openBatch(page);
      await expect(page.getByRole("article")).toHaveCount(REQUIREMENTS.length);
      for (const name of REQUIREMENTS) {
        const verdicts = requirement(page, name).getByText(/^満た(す|さない)$/);
        await expect(verdicts.first()).toHaveText("満たす");
        await expect(
          requirement(page, name).getByText("満たさない", { exact: true }),
        ).toHaveCount(0);
      }
      await expect(page.getByText(/が変わった/)).toHaveCount(0);
      await expect(page.getByLabel("records の総数")).toHaveValue("1000000");
      await expect(page.getByLabel("期限の時刻 (時:分)")).toHaveValue("06:00");
      await expect(diagram(page)).toContainText("Worker × 3");
      expect(page.url()).toContain("#batch=%7B%22records%22%3A1000000");
    });

    test("状態遷移: batch を選んでから Web を選び直す → Web の入力欄と 6 つの要求に戻り、URL が構成に変わる", async ({
      page,
    }) => {
      await openBatch(page);
      await page.getByRole("button", { name: "Web", exact: true }).click();
      await expect(requirement(page, "処理能力")).toBeVisible({
        timeout: 20_000,
      });
      await settled(page);
      await expect(page.getByRole("article")).toHaveCount(6);
      await expect(page.getByLabel("App の台数")).toHaveValue("5");
      await expect(page.getByLabel("records の総数")).toHaveCount(0);
      expect(page.url()).toContain("#spec=%7B");
    });
  });

  test.describe("対策を 1 つ変えると、影響を受ける要求と、その根拠を示す", () => {
    test("同値分割: checkpoint を外す → Completion が「満たさない」に変わり、開くと最悪の完了と、いちばん遅くなる障害の時刻が出る", async ({
      page,
    }) => {
      await openBatch(page);
      await page.getByText("checkpoint から再開する").click();
      const completion = requirement(page, COMPLETION);
      await expect(completion).toContainText(CHANGED, { timeout: 20_000 });
      await expect(page.getByLabel("checkpoint の間隔 (records)")).toHaveCount(
        0,
      );
      await expect(diagram(page)).toContainText("3 Item");
      await expand(page, COMPLETION);
      const worst = completion.getByRole("row").filter({ hasText: SWEEP });
      await expect(worst).toContainText("満たさない");
      await expect(worst).toContainText(
        "06:58:53 に完了。いちばん遅くなる障害の時刻は 00:30 (同じ遅さなら早いほう)",
      );
      // 表が列の幅に収まり、観測の文が端で切れない。
      await expect(worst.getByText(/06:58:53 に完了/)).toBeInViewport({
        ratio: 1,
      });
      // ほかの 3 つの要求は、判定が変わらない。
      await expect(page.getByText(/判定が変わった/)).toHaveCount(1);
    });

    test("同値分割: 冪等を外す → 「二重書き込み禁止」が「満たさない」に変わり、開くと Worker の言葉の反例と、1 件以上の重複が出る", async ({
      page,
    }) => {
      await openBatch(page);
      await page.getByText("冪等にする").click();
      const duplicate = requirement(page, DUPLICATE);
      await expect(duplicate).toContainText(CHANGED, { timeout: 20_000 });
      await expect(diagram(page)).toContainText("書き込みは冪等でない");
      await expand(page, DUPLICATE);
      await expect(duplicate).toContainText("6. 配信 1 が Storage に書き込む");
      const rows = duplicate.getByRole("row");
      await expect(rows.filter({ hasText: "障害なし" })).toContainText(
        "重複 0 件",
      );
      await expect(
        rows.filter({ hasText: "Worker 1 台停止を 8 通りの時刻で" }),
      ).toContainText(/重複 [1-9][\d,]* 件/);
      // 件数は見せるだけで、判定には使わない。
      await expect(rows.getByText("判定に使わない")).toHaveCount(2);
    });
  });

  test.describe("ack の順番を変えると、データ消失なしが破れる", () => {
    test("同値分割: 「書き込んでから ack を返す」を外す → 「データ消失なし」が「満たさない」に変わり、開くと 4 手の反例と、1 件以上の欠損が出る", async ({
      page,
    }) => {
      await openBatch(page);
      await page.getByText("書き込んでから ack を返す").click();
      const lost = requirement(page, "データ消失なし");
      await expect(lost).toContainText(CHANGED, { timeout: 20_000 });
      await expect(diagram(page)).toContainText("ack は書き込みの前");
      await expand(page, "データ消失なし");
      await expect(lost).toContainText("3. 配信 0 が ack を返す");
      await expect(lost).toContainText("4. Worker 0 が止まる");
      const rows = lost.getByRole("row");
      await expect(rows.filter({ hasText: "障害なし" })).toContainText(
        "欠損 0 件",
      );
      await expect(
        rows.filter({ hasText: "Worker 1 台停止を 8 通りの時刻で" }),
      ).toContainText(/欠損 [1-9][\d,]* 件/);
      // 返事のあとで止まると、その仕事は完了できない。構造の要求も破れる (設計の判定表)。
      await expect(
        requirement(page, "受理した仕事を障害で失わない構造"),
      ).toContainText(CHANGED);
      // ack を返した仕事の書き込みが届かないので、出力は揃わない。Completion も「完了しない」で、満たさない。
      const completion = requirement(page, "Completion 06:00 までに完了");
      await expect(completion).toContainText(CHANGED);
      await expand(page, "Completion 06:00 までに完了");
      await expect(
        completion
          .getByRole("row")
          .filter({ hasText: "Worker 1 台停止を 8 通りの時刻で" }),
      ).toContainText("完了しない");
      // 二重書き込みは変わらない。
      await expect(page.getByText(/判定が変わった/)).toHaveCount(3);
      await expect(page).toHaveURL(/%22ack_before_write%22%3Atrue/);
    });

    test("同値分割: ack の順番の項目がない、前に渡された URL を開く → 読めて、「書き込んでから ack を返す」は入", async ({
      page,
    }) => {
      const old = {
        records: 1_000_000,
        workers: 3,
        records_per_second: 30,
        checkpoint_interval: 1000,
        start: 1800,
        deadline: 21_600,
        visibility_timeout: null,
        max_attempts: 5,
        idempotent_write: true,
      };
      await page.goto(`/#batch=${encodeURIComponent(JSON.stringify(old))}`);
      await expect(requirement(page, COMPLETION)).toBeVisible({
        timeout: 20_000,
      });
      await expect(
        page.getByRole("switch", { name: "書き込んでから ack を返す" }),
      ).toBeChecked();
      await expect(page.getByText("URL の構成を読めなかった")).toHaveCount(0);
    });
  });

  test.describe("処理時間をばらつかせると、長引いた Item に再配信が起きる", () => {
    test("同値分割: 「ばらつく」を入れる → 構成図が平均の時間になり、構造の要求を開くと、timeout の仮定が破れた回数が出る", async ({
      page,
    }) => {
      await openBatch(page);
      await expect(diagram(page)).toContainText("1 Item 33.4 秒");
      await page.getByText("ばらつく (指数分布)").click();
      await expect(diagram(page)).toContainText("平均 33.4 秒", {
        timeout: 20_000,
      });
      await settled(page);
      const structure = requirement(page, "受理した仕事を障害で失わない構造");
      await expand(page, "受理した仕事を障害で失わない構造");
      // 再配信までの時間は 120 秒。処理が平均 33.4 秒でばらつくと、120 秒を超える Item が出る。
      await expect(structure).toContainText(
        /timeout は、配信が失われたときだけ起きる。「全量 999 件、障害なし」で \d+ 回破れた。/,
      );
      await expect(page).toHaveURL(/%22varying_service%22%3Atrue/);
      // 判定は変わらない。検査器は、時間を読まない。
      await expect(page.getByText(/判定が変わった/)).toHaveCount(0);
    });
  });

  test.describe("画面の URL を渡すと、同じ入力と同じ所見を開ける", () => {
    test("同値分割: Worker を 4 台にして checkpoint を外した画面の URL を、別のページで開く → 同じ入力欄と、同じ判定", async ({
      page,
      context,
    }) => {
      await openBatch(page);
      await page.getByLabel("Worker の台数").fill("4");
      await page.getByText("checkpoint から再開する").click();
      await expect(page).toHaveURL(/%22workers%22%3A4%2C/, { timeout: 20_000 });
      await expect(page).toHaveURL(/%22checkpoint_interval%22%3Anull/);
      await settled(page);
      const verdicts = async (target: Page) =>
        Promise.all(
          REQUIREMENTS.map((name) =>
            requirement(target, name)
              .getByText(/^満た(す|さない)$/)
              .first()
              .innerText(),
          ),
        );
      const other = await context.newPage();
      await other.goto(page.url());
      await expect(requirement(other, COMPLETION)).toBeVisible({
        timeout: 20_000,
      });
      await settled(other);
      await expect(other.getByLabel("Worker の台数")).toHaveValue("4");
      await expect(other.getByLabel("checkpoint の間隔 (records)")).toHaveCount(
        0,
      );
      await expect(diagram(other)).toContainText("Worker × 4");
      expect(await verdicts(other)).toEqual(await verdicts(page));
      expect(other.url()).toBe(page.url());
    });

    test("同値分割: JSON でない入力を batch= に置いた URL → 読めなかったと知らせ、「既定の構成に戻す」で Web の既定に戻れる", async ({
      page,
    }) => {
      await page.goto("/#batch=%7B");
      await expect(page.getByText("URL の構成を読めなかった")).toBeVisible({
        timeout: 20_000,
      });
      await page.getByRole("button", { name: "既定の構成に戻す" }).click();
      await expect(requirement(page, "処理能力")).toBeVisible({
        timeout: 20_000,
      });
    });
  });

  test.describe("検証を通らない入力を、入力欄の下に知らせる", () => {
    test("デシジョンテーブル: Worker を 0 台、間隔を 400000、期限を「6 時」にする → それぞれの欄の下に理由が出て、前の所見を残す。直すと消える", async ({
      page,
    }) => {
      await openBatch(page);
      const workers = page.getByLabel("Worker の台数");
      await workers.fill("0");
      await expect(page.getByText("0 は書けない。")).toBeVisible({
        timeout: 20_000,
      });
      await expect(page.getByText(STALE)).toBeVisible();
      await expect(page.getByRole("article")).toHaveCount(REQUIREMENTS.length);
      await workers.fill("3");
      await expect(page.getByText("0 は書けない。")).toBeHidden({
        timeout: 20_000,
      });

      const interval = page.getByLabel("checkpoint の間隔 (records)");
      await interval.fill("400000");
      await expect(
        page.getByText("Worker 1 台の担当分を超えている。"),
      ).toBeVisible({ timeout: 20_000 });
      await interval.fill("1000");
      await expect(
        page.getByText("Worker 1 台の担当分を超えている。"),
      ).toBeHidden({ timeout: 20_000 });

      const deadline = page.getByLabel("期限の時刻 (時:分)");
      await deadline.fill("6 時");
      await expect(
        page.getByText("数か、05:30 の形の時刻を書く。"),
      ).toBeVisible();
      await deadline.fill("03:00");
      await expect(
        requirement(page, "Completion 03:00 までに完了"),
      ).toContainText("満たさない", { timeout: 20_000 });
      await expect(page.getByText(STALE)).toBeHidden();
    });

    test("同値分割: records を 2000001、間隔を 1 にする → Item の数が上限を超えたことを、場所つきで上に知らせる", async ({
      page,
    }) => {
      await openBatch(page);
      await page.getByLabel("checkpoint の間隔 (records)").fill("1");
      await page.getByLabel("records の総数").fill("2000001");
      const alert = page.getByText("この構成は検証を通らない").locator("..");
      await expect(page.getByText("workload.items")).toBeVisible({
        timeout: 20_000,
      });
      await expect(alert).toBeVisible();
      await expect(page.getByText(STALE)).toBeVisible();
    });
  });

  test.describe("走らせる仕事量が多すぎる入力を、理由つきで断る", () => {
    test("同値分割: records を 4 億にして Item を 40 万個にする → 届ける回数が多すぎると上に知らせ、前の所見を残す。戻すと消える", async ({
      page,
    }) => {
      await openBatch(page);
      const records = page.getByLabel("records の総数");
      await records.fill("400000000");
      const reason = page.getByText(
        "Item の数と届ける回数が多すぎて、ブラウザでは走らせられない。",
      );
      await expect(reason).toBeVisible({ timeout: 20_000 });
      await expect(page.getByText(STALE)).toBeVisible();
      await expect(page.getByRole("article")).toHaveCount(REQUIREMENTS.length);
      await records.fill("1000000");
      await expect(reason).toBeHidden({ timeout: 20_000 });
      await expect(page.getByText(STALE)).toBeHidden();
    });
  });

  test.describe("batch の入力、構成図、要求の結果が、一目で見える", () => {
    test.use({ viewport: { width: 1440, height: 900 } });

    test("同値分割: 幅 1440、高さ 900 の画面で batch を開いた直後 → 最後の入力欄、構成図、最後の要求が、どれも画面の中にある", async ({
      page,
    }) => {
      await openBatch(page);
      for (const part of [
        page.getByText("自分で決める"),
        diagram(page),
        requirement(page, COMPLETION),
      ]) {
        await expect(part).toBeInViewport({ ratio: 1 });
      }
    });
  });

  test.describe("アクセシビリティの検査を通り、見た目が基準と一致する", () => {
    test.use({ viewport: { width: 1440, height: 900 } });

    test("同値分割: 既定の batch で、Completion の根拠を開いた画面 → axe の違反が 0 件", async ({
      page,
    }) => {
      await openBatch(page);
      await expand(page, COMPLETION);
      const { violations } = await new AxeBuilder({ page }).analyze();
      expect(
        violations.map(({ id, nodes }) => `${id}: ${String(nodes.length)}`),
      ).toEqual([]);
    });

    test("同値分割: 既定の batch を開いた直後の画面 → 文字を除いて、基準のスクリーンショットと一致する", async ({
      page,
    }) => {
      await openBatch(page);
      // 文字は透明にして比べる (ADR-0032)。
      await expect(page).toHaveScreenshot("default-batch.png", {
        maxDiffPixels: 200,
        stylePath: "e2e/screenshot.css",
      });
    });
  });
});
