import AxeBuilder from "@axe-core/playwright";
import { type Page, expect, test } from "@playwright/test";
import defaultWeb from "../../fixtures/spec/default-web/input.json" with { type: "json" };
import threeErrors from "../../fixtures/spec/three-errors/input.json" with { type: "json" };
import unknownField from "../../fixtures/spec/unknown-field/input.json" with { type: "json" };

const DUPLICATE = "二重書き込み禁止";
const CAPACITY = "処理能力";
const AVAILABILITY = "Availability 99.95% (30 日)";
const LATENCY = "Latency 300 ms 以内が 99%";
const REQUIREMENTS = [
  DUPLICATE,
  "データ消失なし",
  "受理した仕事を障害で失わない構造",
  CAPACITY,
  AVAILABILITY,
  LATENCY,
];
const CHANGED = "判定が変わった: 満たす → 満たさない";
const STALE = "入力を直すまで、前の構成の結果を出している";

/** 要求 1 つの行。見出し、判定、開いた根拠を含む。 */
function requirement(page: Page, name: string) {
  return page.getByRole("article", { name, exact: true });
}

function diagram(page: Page) {
  return page.getByRole("img", { name: /いまの構成/ });
}

/** 画面を開き、最初の所見が出るまで待つ。 */
async function open(page: Page, path = "/") {
  await page.goto(path);
  await expect(requirement(page, CAPACITY)).toBeVisible({ timeout: 20_000 });
}

/** エンジンの答えが出て、画面が落ち着くまで待つ。 */
async function settled(page: Page) {
  await expect(page.getByText("計算している")).toBeHidden({ timeout: 20_000 });
}

/** 要求の行を開いて、根拠を出す。 */
async function expand(page: Page, name: string) {
  await requirement(page, name).getByRole("button").first().click();
}

test.describe("main", () => {
  test.describe("URL に構成がなければ、既定の Web の構成を開いて所見を出す", () => {
    test("同値分割: 何も付けない URL → 6 つの要求がどれも「満たす」で、URL に構成が入る", async ({
      page,
    }) => {
      await open(page);
      for (const name of REQUIREMENTS) {
        const verdicts = requirement(page, name).getByText(/^満た(す|さない)$/);
        await expect(verdicts.first()).toHaveText("満たす");
        // 閉じている根拠の中の、場面ごとの判定も数える。
        await expect(
          requirement(page, name).getByText("満たさない", { exact: true }),
        ).toHaveCount(0);
      }
      await expect(page.getByLabel("App の台数")).toHaveValue("5");
      expect(page.url()).toContain("#spec=%7B");
    });
  });

  test.describe("配っているソフトウェアのライセンスを、画面から開ける", () => {
    test("同値分割: 「ライセンス」のリンク先を取りに行く → npm のパッケージと Rust の crate の名前と、ライセンスの本文がある", async ({
      page,
      request,
    }) => {
      await open(page);
      const href = await page
        .getByRole("link", { name: "ライセンス" })
        .getAttribute("href");
      const text = await (await request.get(href ?? "")).text();
      for (const name of ["react-dom", "libm", "serde_json", "ts-rs"]) {
        expect(text).toContain(`- ${name} `);
      }
      expect(text).toContain("Apache License");
      expect(text).toContain("Permission is hereby granted, free of charge");
    });
  });

  test.describe("対策を 1 つ変えると、影響を受ける要求と、その根拠を示す", () => {
    test("同値分割: 冪等を外す → 「二重書き込み禁止」が「満たさない」に変わり、開くと 6 手の反例が出る", async ({
      page,
    }) => {
      await open(page);
      await page.getByText("冪等にする").click();
      const duplicate = requirement(page, DUPLICATE);
      await expect(duplicate).toContainText(CHANGED, { timeout: 20_000 });
      await expect(diagram(page)).toContainText("書き込みは冪等でない");
      await expand(page, DUPLICATE);
      await expect(duplicate).toContainText("6 手の反例がある");
      await expect(duplicate).toContainText("6. 送信 1 が DB に書き込む");
      await expect(duplicate).not.toContainText("7. ");
    });

    test("同値分割: 送信回数を 3 回にする → Availability を開くと、ピークの DB の障害が「回復しない」", async ({
      page,
    }) => {
      await open(page);
      await page.getByLabel("送信回数の上限").click();
      await page.getByRole("option", { name: "3 回" }).click();
      const availability = requirement(page, AVAILABILITY);
      await expect(availability).toContainText(CHANGED, { timeout: 20_000 });
      await expand(page, AVAILABILITY);
      await expect(
        availability
          .getByRole("table", { name: "場面ごとの観測" })
          .getByRole("row", { name: /ピーク 300 件\/秒、60 秒に DB/ }),
      ).toContainText("600 秒観測しても回復しない");
    });
  });

  test.describe("response の順番を変えると、データ消失なしが破れる", () => {
    test("同値分割: 「書き込んでから返す」を外す → 「データ消失なし」が「満たさない」に変わり、開くと 4 手の反例が出る", async ({
      page,
    }) => {
      await open(page);
      await page.getByText("書き込んでから返す").click();
      const lost = requirement(page, "データ消失なし");
      await expect(lost).toContainText(CHANGED, { timeout: 20_000 });
      await expect(diagram(page)).toContainText("response は書き込みの前");
      await expand(page, "データ消失なし");
      await expect(lost).toContainText("3. 送信 0 が response を返す");
      await expect(lost).toContainText("4. App 0 が止まる");
      // 戻すと、元の時点 (処理時間の 8 割) で書き込む構成に戻る。
      await page.getByText("書き込んでから返す").click();
      await expect(lost).toContainText("判定が変わった: 満たさない → 満たす", {
        timeout: 20_000,
      });
      await expect(page).toHaveURL(/%22effect_at%22%3A0\.8/);
    });
  });

  test.describe("App が多い構成も、検査を最後まで終える", () => {
    test("デシジョンテーブル: App を 5 台、100 台にする → どちらも安全性は 222 状態を調べて「満たす」で、開くと数え方が書いてある", async ({
      page,
    }) => {
      await open(page);
      const duplicate = requirement(page, DUPLICATE);
      await expect(duplicate).toContainText("検査、シミュレーション: 222 状態");
      await page.getByLabel("App の台数").fill("100");
      await expect(diagram(page)).toContainText("App × 100");
      await settled(page);
      // 台数を増やしても、調べる状態の数は変わらない。打ち切らない。
      await expect(duplicate).toContainText("検査、シミュレーション: 222 状態");
      await expect(
        duplicate.getByText("満たす", { exact: true }),
      ).toBeVisible();
      await expect(page.getByText("判定できない")).toHaveCount(0);
      await expand(page, DUPLICATE);
      await expect(duplicate).toContainText(
        "停止 1 回、DB の障害 1 回までの範囲で 222 状態をすべて調べた。違反はない。App の番号だけが違う状態は、1 つと数える。",
      );
    });
  });

  test.describe("処理時間を一定にできる", () => {
    test("同値分割: 「ばらつく」を外して、開き直す → 構成図が 1 件の時間になり、URL の処理時間が fixed になる。開き直しても切のままで、6 つの要求は満たす", async ({
      page,
    }) => {
      await open(page);
      await expect(diagram(page)).toContainText("平均 20 ms");
      await page.getByText("ばらつく (指数分布)").click();
      await expect(diagram(page)).toContainText("1 件 20 ms");
      await expect(page).toHaveURL(
        /%22kind%22%3A%22fixed%22%2C%22time%22%3A0\.02/,
        {
          timeout: 20_000,
        },
      );
      await page.reload();
      await expect(requirement(page, CAPACITY)).toBeVisible({
        timeout: 20_000,
      });
      await settled(page);
      await expect(
        page.getByRole("switch", { name: "ばらつく (指数分布)" }),
      ).not.toBeChecked();
      await expect(page.getByLabel("平均の処理時間 (ms)")).toHaveValue("20");
      await expect(
        page.getByRole("article").getByText("満たさない", { exact: true }),
      ).toHaveCount(0);
    });
  });

  test.describe("画面の URL を渡すと、同じ構成と同じ所見を開ける", () => {
    test("同値分割: App を 3 台、DB を非同期複製にした画面の URL を、別のページで開く → 同じ入力欄と同じ所見", async ({
      page,
      context,
    }) => {
      await open(page);
      await page.getByLabel("App の台数").fill("3");
      await page.getByLabel("DB の組み方").click();
      await page.getByRole("option", { name: "2 台、非同期複製" }).click();
      await expect(requirement(page, "データ消失なし")).toContainText(CHANGED, {
        timeout: 20_000,
      });
      await settled(page);

      const other = await context.newPage();
      await open(other, page.url());
      await settled(other);
      await expect(other.getByLabel("App の台数")).toHaveValue("3");
      await expect(other.getByLabel("複製の遅れ (秒)")).toHaveValue("1");
      for (const name of REQUIREMENTS) {
        const shown = await requirement(page, name).innerText();
        // 別のページには「直前との違い」がない。
        const expected = shown.replace(/(判定|場面の答え)が変わった.*\n/, "");
        await expect(requirement(other, name)).toHaveText(expected, {
          useInnerText: true,
        });
      }
    });
  });

  test.describe("検証を通らない構成を、誤りの場所つきで知らせる", () => {
    test("同値分割: fixtures/spec/three-errors の Spec を URL に置く → 3 つの誤りの場所が出て、所見は出ない", async ({
      page,
    }) => {
      const spec = encodeURIComponent(JSON.stringify(threeErrors));
      await page.goto(`/#spec=${spec}`);
      await expect(page.getByText("URL の構成は検証を通らない")).toBeVisible();
      for (const path of [
        "stage.pool.replicas",
        "slos[1].objective",
        "scenarios[2].faults[0].at",
      ]) {
        await expect(page.getByText(path, { exact: true })).toBeVisible();
      }
      await expect(page.getByText("まだ結果がない。")).toBeVisible();
    });

    test("同値分割: fixtures/spec/unknown-field の Spec を URL に置く → 知らない項目の場所が 2 つ出て、書き間違いを確かめるように言い、所見は出ない", async ({
      page,
    }) => {
      const spec = encodeURIComponent(JSON.stringify(unknownField));
      await page.goto(`/#spec=${spec}`);
      await expect(page.getByText("URL の構成は検証を通らない")).toBeVisible();
      for (const path of [
        "stage.pool.replica",
        "scenarios[2].faults[0].at.colour",
      ]) {
        await expect(page.getByText(path, { exact: true })).toBeVisible();
      }
      await expect(
        page.getByText(
          "知らない項目である。名前の書き間違いでないか確かめる。",
        ),
      ).toHaveCount(2);
      await expect(page.getByText("まだ結果がない。")).toBeVisible();
    });

    test("同値分割: 知らない項目のある batch の入力を URL に置く → 知らない項目の場所が出て、所見は出ない", async ({
      page,
    }) => {
      const input = {
        records: 1_000_000,
        workers: 3,
        records_per_second: 30,
        checkpoint_interval: 1000,
        start: 1800,
        deadline: 21_600,
        visibility_timeout: null,
        max_attempts: 5,
        idempotent_write: true,
        worker: 4,
      };
      await page.goto(`/#batch=${encodeURIComponent(JSON.stringify(input))}`);
      await expect(page.getByText("URL の構成は検証を通らない")).toBeVisible();
      await expect(page.getByText("worker", { exact: true })).toBeVisible();
      await expect(page.getByText("まだ結果がない。")).toBeVisible();
    });

    test("デシジョンテーブル: App の台数を 0 にする、空にする → 欄の下に「0 は書けない。」、「数を書く。」が出て、前の結果を残す", async ({
      page,
    }) => {
      await open(page);
      const replicas = page.getByLabel("App の台数");
      await replicas.fill("0");
      await expect(page.getByText("0 は書けない。")).toBeVisible();
      await expect(page.getByText(STALE)).toBeVisible();
      await expect(requirement(page, CAPACITY)).toContainText("600 件/秒");
      await replicas.fill("");
      await expect(page.getByText("数を書く。")).toBeVisible();
      await replicas.fill("5");
      await expect(page.getByText("数を書く。")).toBeHidden();
      await expect(page.getByText(STALE)).toBeHidden({ timeout: 20_000 });
    });
  });

  test.describe("重い構成でも、打ち切って答える", () => {
    test("同値分割: 毎秒 2,000 件、App 200 台の構成を URL で開く → 所見が出て、Availability は「判定できない」になり、開くと打ち切ったと出る", async ({
      page,
    }) => {
      test.setTimeout(120_000);
      const heavy = {
        ...defaultWeb,
        stage: {
          ...defaultWeb.stage,
          pool: { ...defaultWeb.stage.pool, replicas: 200 },
        },
        workload: { kind: "open", normal: 2000, peak: 2000 },
      };
      await page.goto(`/#spec=${encodeURIComponent(JSON.stringify(heavy))}`);
      const availability = requirement(page, AVAILABILITY);
      await expect(availability).toBeVisible({ timeout: 90_000 });
      await expect(
        availability.getByText("判定できない").first(),
      ).toBeVisible();
      await expect(page.getByLabel("App の台数")).toHaveValue("200");
      await expand(page, AVAILABILITY);
      // 到着は 30 万件まで。毎秒 2,000 件なら約 150 秒で止まり、障害のあと 240 秒を見届けられない。
      await expect(
        availability.getByText(
          /1[45]\d 秒で打ち切った。障害のあと 240 秒を見届けられず、回復したかどうかは分からない/,
        ),
      ).toHaveCount(4);
    });
  });

  test.describe("観測では失敗が見えない過負荷を、待ち行列の式で「満たさない」と答える", () => {
    test("同値分割: 毎秒 800 件が届き、処理能力は 750 件で、client が 30 秒待つ構成を URL で開く → Availability は「満たさない」で、開くと「待ち行列が伸び続ける」と出る", async ({
      page,
    }) => {
      const patient = {
        ...defaultWeb,
        stage: {
          ...defaultWeb.stage,
          delivery: {
            ...defaultWeb.stage.delivery,
            redelivery: { kind: "clientRetry", timeout: 30 },
          },
        },
        workload: { kind: "open", normal: 800, peak: 800 },
        scenarios: [{ load: "normal", faults: [] }],
      };
      await page.goto(`/#spec=${encodeURIComponent(JSON.stringify(patient))}`);
      const availability = requirement(page, AVAILABILITY);
      await expect(availability).toBeVisible({ timeout: 60_000 });
      await expect(
        availability.getByText("満たさない", { exact: true }).first(),
      ).toBeVisible();
      await expand(page, AVAILABILITY);
      await expect(
        availability.getByText(
          "負荷 800 件/秒が、処理能力 750 件/秒以上。待ち行列が伸び続ける (待ち行列の式)",
        ),
      ).toBeVisible();
    });
  });

  test.describe("構成の入力、構成図、要求の結果が、一目で見える", () => {
    test.use({ viewport: { width: 1440, height: 900 } });

    test("同値分割: 幅 1440、高さ 900 の画面で開いた直後 → 最後の入力欄、構成図、最後の要求が、どれも画面の中にある", async ({
      page,
    }) => {
      await open(page);
      for (const part of [
        page.getByLabel("Latency の目標 (%)"),
        diagram(page),
        requirement(page, LATENCY),
      ]) {
        await expect(part).toBeInViewport({ ratio: 1 });
      }
    });

    test("同値分割: 根拠を 2 つ開いて、いちばん下まで送る → 入力欄と構成図は画面に留まる", async ({
      page,
    }) => {
      await open(page);
      await expand(page, AVAILABILITY);
      await expand(page, LATENCY);
      await page.evaluate(() => {
        window.scrollTo(0, document.documentElement.scrollHeight);
      });
      expect(await page.evaluate(() => window.scrollY)).toBeGreaterThan(100);
      for (const part of [
        page.getByLabel("通常の到着率 (件/秒)"),
        diagram(page),
      ]) {
        await expect(part).toBeInViewport({ ratio: 1 });
      }
    });
  });

  test.describe("アクセシビリティの検査を通り、見た目が基準と一致する", () => {
    test.use({ viewport: { width: 1440, height: 900 } });

    test("同値分割: 既定の構成で、Availability の根拠を開いた画面 → axe の違反が 0 件", async ({
      page,
    }) => {
      await open(page);
      await expand(page, AVAILABILITY);
      await settled(page);
      const { violations } = await new AxeBuilder({ page }).analyze();
      expect(
        violations.map(({ id, nodes }) => `${id}: ${String(nodes.length)}`),
      ).toEqual([]);
    });

    test("同値分割: 既定の構成を開いた直後の画面 → 文字を除いて、基準のスクリーンショットと一致する", async ({
      page,
    }) => {
      await open(page);
      await settled(page);
      // 文字は透明にして比べる。文字の輪郭は、機械のフォントの描き方でずれる。
      // 構成図の枠の線は約 1,500 画素。その色が変われば落ちる。
      await expect(page).toHaveScreenshot("default-web.png", {
        maxDiffPixels: 200,
        stylePath: "e2e/screenshot.css",
      });
    });
  });
});
