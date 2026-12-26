import { defineConfig } from "@playwright/test";

// @types/node を入れていないので、使う分だけ宣言する。
declare const process: { readonly env: Record<string, string | undefined> };

const url = "http://localhost:4173";

export default defineConfig({
  testDir: "e2e",
  reporter: "list",
  use: {
    baseURL: url,
    launchOptions: {
      args: (process.env.E2E_CHROMIUM_ARGS ?? "").split(" ").filter(Boolean),
    },
  },
  webServer: {
    command: "node_modules/.bin/vite preview --port 4173 --strictPort",
    url,
  },
});
