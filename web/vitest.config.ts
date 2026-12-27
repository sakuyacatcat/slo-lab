import { defineConfig } from "vitest/config";

export default defineConfig({
  test: {
    include: ["src/**/*.test.ts"],
    setupFiles: ["vitest.setup.ts"],
    reporters: ["verbose"],
    // 変換した module を、中身の文字列から作った鍵でディスクに覚える機能。Wasm は文字列として読むと
    // 違いが消えるバイトがあるので、作り直した Wasm に古い結果が使われる。
    fsModuleCache: false,
  },
});
