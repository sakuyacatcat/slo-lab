// ADR-0003 の表。ディレクトリごとに、import してよい相手のパスを並べる。
// app は制限がないので行を持たない。
const mayImport = {
  generated: ["^src/generated/"],
  domain: ["^src/(domain|generated)/"],
  engine: ["^src/(engine|domain|generated)/", "^wasm/"],
  ui: [
    "^src/(ui|domain|generated)/",
    "node_modules/(react|@cloudscape-design/components)/",
  ],
};
const directories = [...Object.keys(mayImport), "app"].join("|");
const testTools = "node_modules/(vitest|@fast-check/vitest)/";

module.exports = {
  forbidden: [
    ...Object.entries(mayImport).map(([directory, allowed]) => ({
      name: `not-in-table-${directory}`,
      severity: "error",
      from: { path: `^src/${directory}/` },
      to: { pathNot: [...allowed, testTools] },
    })),
    {
      name: "outside-src-undeclared",
      severity: "error",
      from: { path: "^src/" },
      to: {
        pathNot: "^(src|wasm)/",
        dependencyTypesNot: ["npm", "npm-dev", "core"],
      },
    },
    {
      name: "not-in-table-e2e",
      severity: "error",
      from: { path: "^e2e/" },
      to: {
        pathNot: [
          "^e2e/",
          "^../fixtures/",
          "node_modules/(@playwright/test|@axe-core/playwright)/",
        ],
      },
    },
    {
      name: "test-tools-outside-tests",
      severity: "error",
      from: { path: "^src/", pathNot: "\\.test\\.ts$" },
      to: { path: testTools },
    },
    {
      name: "no-circular",
      severity: "error",
      from: { path: "^src/" },
      to: { circular: true },
    },
  ],
  required: [
    {
      // ありえない相手を要求して、表に行のないディレクトリのファイルをすべて落とす。
      name: "directory-not-in-table",
      severity: "error",
      module: { path: "^src/", pathNot: `^src/(${directories})/` },
      to: { path: "^$" },
    },
  ],
  options: {
    doNotFollow: { path: "node_modules" },
    enhancedResolveOptions: {
      exportsFields: ["exports"],
      conditionNames: ["import", "default"],
    },
    tsPreCompilationDeps: true,
  },
};
