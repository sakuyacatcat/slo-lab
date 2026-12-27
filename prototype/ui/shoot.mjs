// ビルドした画面を開き、配置ごとに対策を切り替えて、スクリーンショットを screenshots/ に撮る。
// 先に `npm run build` を走らせておく。期待した表示が出なければ、例外で終わる。
import { mkdirSync } from "node:fs";
import { chromium } from "playwright";
import { preview } from "vite";

const LAYOUTS = [
  { id: "a", button: "A: 左右に分ける" },
  { id: "b", button: "B: 上に構成、下にカード" },
  { id: "c", button: "C: 一覧と下のパネル" },
];
const DUPLICATE = "二重書き込み禁止";
const AVAILABILITY = "Availability 99.95% (30 日)";

/** 要求の根拠を開く。配置ごとに、押す場所が違う。 */
async function open(page, layout, requirement) {
  if (layout === "a") {
    await page.getByRole("button", { name: requirement, exact: true }).click();
  } else if (layout === "b") {
    await page.getByText(requirement, { exact: true }).click();
  } else {
    await page.getByRole("row").filter({ hasText: requirement }).click();
  }
}

async function visible(page, text) {
  await page.getByText(text).first().waitFor({ state: "visible", timeout: 5000 });
}

/** 選択の印や開閉の動きが終わってから撮る。 */
async function shoot(page, path) {
  await page.waitForTimeout(500);
  await page.screenshot({ path });
}

mkdirSync("screenshots", { recursive: true });
const server = await preview({ preview: { port: 4174, strictPort: true } });
const browser = await chromium.launch();
try {
  for (const { id, button } of LAYOUTS) {
    const page = await browser.newPage({
      viewport: { width: 1440, height: 1100 },
      deviceScaleFactor: 2,
    });
    await page.goto("http://localhost:4174/");
    await page.getByRole("button", { name: button }).click();
    await visible(page, DUPLICATE);
    await shoot(page, `screenshots/${id}-1-default.png`);

    // 冪等を外すと、二重書き込み禁止が満たさないに変わり、6 手の反例が開ける。
    await page.getByText("冪等にする").click();
    await visible(page, "書き込みは冪等でない");
    await visible(page, "満たす → 満たさない");
    await open(page, id, DUPLICATE);
    await visible(page, "6. 送信 1 が DB に書き込む");
    await shoot(page, `screenshots/${id}-2-idempotency-off.png`);

    // 送信回数を 3 回にすると、DB の障害から回復しなくなる。
    await page.getByRole("button", { name: /送信回数の上限/ }).click();
    await page.getByRole("option", { name: "3 回 (retry 2 回)" }).click();
    await visible(page, "送信は 3 回まで、timeout 1 秒");
    await visible(page, "根拠が変わった");
    await open(page, id, AVAILABILITY);
    await visible(page, "600 秒観測しても回復しない");
    await shoot(page, `screenshots/${id}-3-three-attempts.png`);
    await page.close();
    console.log(`OK: 配置 ${id.toUpperCase()}`);
  }
} finally {
  await browser.close();
  await server.close();
}
