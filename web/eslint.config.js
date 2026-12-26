import vitest from "@vitest/eslint-plugin";
import { defineConfig, globalIgnores } from "eslint/config";
import tseslint from "typescript-eslint";

const visibleImport = [
  {
    selector: "ImportExpression > :not(Literal).source",
    message:
      "import() の相手は文字列で書く。変数で書くと、依存の向きを調べられない。",
  },
  {
    selector:
      "NewExpression[callee.name='URL']:has(MetaProperty) > :first-child:not(Literal[value=/^[.][^.]/])",
    message:
      "new URL(…, import.meta.url) は「./」で始まる文字列だけを指す。別のディレクトリを指すと、依存の向きを調べられない。",
  },
];

const pureCore = [
  {
    selector: "ThrowStatement",
    message: "domain は throw しない。Result を返す。",
  },
  {
    selector:
      ":not(MemberExpression, TSTypeReference) > Identifier[name=/^(Date|Math)$/]",
    message:
      "domain は時計と乱数を読まない。Date と Math は、Math.max のようにメンバーを名指しして使う。",
  },
  {
    selector: "MetaProperty[meta.name='import']",
    message: "domain は import.meta を読まない。値は引数で受け取る。",
  },
];

const describeCall = "CallExpression[callee.name='describe']";
const secondLayer = `${describeCall} ${describeCall}`;
const title = [
  "^(境界値|同値分割|デシジョンテーブル|状態遷移|性質): .+ → .+$",
  "題名は「技法: 代表値 → 期待される挙動」にする。",
];
const threeLayers = [
  {
    selector:
      "ImportDeclaration[source.value=/vitest$/] > .specifiers:not([local.name=/^(describe|it|test|expect|expectTypeOf|fc)$/])",
    message:
      "vitest からは describe、it、test、expect、expectTypeOf、fc だけを、名前を変えずに取り込む。",
  },
  {
    selector:
      "MemberExpression:matches([object.name='describe'], [object.name=/^(it|test)$/]:not([property.name=/^(each|prop)$/]))",
    message: "describe、it、test の変形は、it.each と test.prop だけを使う。",
  },
  {
    selector: `Identifier[name=/^(it|test)$/]:not(ImportSpecifier > *, MemberExpression > .property, ${secondLayer} CallExpression > .callee, ${secondLayer} MemberExpression > .object)`,
    message: "it と test は describe(関数名) > describe(仕様) の中で直接呼ぶ。",
  },
  {
    selector:
      "CallExpression:matches([callee.name=/^(describe|it|test)$/], [callee.callee.object.name=/^(it|test)$/]) > :first-child:not(Literal)",
    message: "題名は文字列で書く。式で組み立てると、題名の形を調べられない。",
  },
  {
    selector: `${describeCall}:not(${describeCall} *) > Literal:first-child:not([value=/^[A-Za-z_$][\\w$.]*$/])`,
    message: "1 段目の describe には、テスト対象の関数名だけを書く。",
  },
  {
    selector:
      "CallExpression[callee.callee.property.name='prop'] > Literal:first-child:not([value=/^性質: .+ → .+$/])",
    message: "性質テストの題名は「性質: 任意の入力 → 成り立つこと」にする。",
  },
];

export default defineConfig(
  globalIgnores(["canary/", "eslint.config.js", ".dependency-cruiser.cjs"]),
  {
    files: ["**/*.{ts,tsx,mts,cts,js,jsx,mjs,cjs}"],
    extends: [tseslint.configs.strictTypeChecked],
    languageOptions: {
      parserOptions: {
        project: ["tsconfig.json", "canary/tsconfig.json"],
        tsconfigRootDir: import.meta.dirname,
      },
    },
    linterOptions: { noInlineConfig: true },
    rules: {
      "@typescript-eslint/ban-ts-comment": [
        "error",
        { "ts-expect-error": true },
      ],
      "@typescript-eslint/consistent-type-assertions": [
        "error",
        { assertionStyle: "never" },
      ],
      "@typescript-eslint/switch-exhaustiveness-check": "error",
      "no-restricted-syntax": ["error", ...visibleImport],
    },
  },
  {
    files: ["src/domain/**"],
    languageOptions: {
      // domain に見せる名前は ECMAScript のものだけにする。tsconfig に DOM を足しても変わらない。
      globals: { globalThis: "off", eval: "off" },
      parserOptions: { lib: ["es2024"] },
    },
    rules: {
      "no-restricted-properties": [
        "error",
        { object: "Math", property: "random" },
        { object: "Date", property: "now" },
      ],
      "no-restricted-syntax": ["error", ...visibleImport, ...pureCore],
      "no-undef": "error",
    },
  },
  {
    files: ["src/**/*.test.ts"],
    plugins: { vitest },
    settings: { vitest: { vitestImports: ["@fast-check/vitest"] } },
    rules: {
      "no-restricted-syntax": ["error", ...visibleImport, ...threeLayers],
      "vitest/max-nested-describe": ["error", { max: 2 }],
      "vitest/require-top-level-describe": "error",
      "vitest/valid-title": [
        "error",
        { mustMatch: { it: title, test: title } },
      ],
    },
  },
  {
    files: ["src/domain/**/*.test.ts"],
    rules: {
      "no-restricted-syntax": [
        "error",
        ...visibleImport,
        ...pureCore,
        ...threeLayers,
      ],
    },
  },
);
