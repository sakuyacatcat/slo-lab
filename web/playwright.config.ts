import { defineConfig } from "@playwright/test";

// @types/node を入れていないので、使う分だけ宣言する。
declare const process: { readonly env: Record<string, string | undefined> };

const local = "http://localhost:4173";
// 公開した画面の URL。あれば、手元でビルドした画面の代わりに、その URL を開く。
const deployed = process.env.E2E_BASE_URL;

export default defineConfig({
  testDir: "e2e",
  testMatch:
    deployed === undefined
      ? [
          "screen.test.ts",
          "batch.test.ts",
          "compare.test.ts",
          "scenes.test.ts",
          "estimate.test.ts",
        ]
      : "deployed.test.ts",
  reporter: "list",
  use: {
    baseURL: deployed ?? local,
    launchOptions: {
      args: (process.env.E2E_CHROMIUM_ARGS ?? "").split(" ").filter(Boolean),
    },
  },
  ...(deployed === undefined && {
    webServer: {
      command: "node_modules/.bin/vite preview --port 4173 --strictPort",
      url: local,
    },
  }),
});
