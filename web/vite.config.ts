import { defineConfig } from "vite";

export default defineConfig({
  // GitHub Pages は、リポジトリの名前の下に配る。相対パスで組めば、置き場所を選ばない。
  base: "./",
  build: {
    // Cloudscape の部品と埋め込みのフォントで、1 つのファイルが 1 MB を超える。
    chunkSizeWarningLimit: 2000,
    rolldownOptions: {
      // Cloudscape の各ファイルにある "use client" は、まとめると意味を持たない。
      onLog(level, log, handler) {
        if (log.code !== "MODULE_LEVEL_DIRECTIVE") {
          handler(level, log);
        }
      },
    },
  },
});
