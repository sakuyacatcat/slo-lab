// src と e2e のわざと規則を破ったファイルに本物の設定で道具をかけ、報告が expected.txt と一致することを確かめる。
//
// Run: node web/canary/check.js

import { spawnSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { join, relative } from "node:path";

const here = import.meta.dirname;
const bin = join(here, "../node_modules/.bin");

const tools = [
  {
    command: [
      "eslint",
      "--config=../eslint.config.js",
      "--format=json",
      "src",
      "e2e",
    ],
    reports: (stdout) =>
      JSON.parse(stdout).flatMap(({ filePath, messages }) =>
        messages.map(
          ({ ruleId, message }) =>
            `${relative(here, filePath)} ${ruleId ?? message}`,
        ),
      ),
  },
  {
    command: [
      "depcruise",
      "--config=../.dependency-cruiser.cjs",
      "--output-type=json",
      "src",
      "e2e",
    ],
    reports: (stdout) =>
      JSON.parse(stdout)
        .summary.violations.filter(({ rule }) => rule.severity === "error")
        .map(({ from, rule, unresolvedTo = "" }) =>
          `${from} ${rule.name} ${unresolvedTo}`.trim(),
        ),
  },
  {
    command: ["tsc", "--project", "tsconfig.json", "--pretty", "false"],
    reports: (stdout) =>
      [...stdout.matchAll(/^(.+)\(\d+,\d+\): error (TS\d+)/gm)].map(
        ([, file, code]) => `${file} ${code}`,
      ),
  },
  {
    // 性質を必ず破るテスト。固定した seed が使われ、失敗の出力に載ることを確かめる (ADR-0005)。
    command: [
      "vitest",
      "run",
      "--root=..",
      "--config=vitest.config.ts",
      "--dir=.",
      "--no-color",
      "src/domain/property.test.ts",
    ],
    reports: (stdout) =>
      [...stdout.matchAll(/^ × canary\/(\S+) .*\n.*\n\{ seed: (\d+)/gm)].map(
        ([, file, seed]) => `${file} seed=${seed}`,
      ),
  },
];

function subtract(lines, others) {
  const rest = [...others];
  return lines.filter((line) => {
    const index = rest.indexOf(line);
    if (index === -1) return true;
    rest.splice(index, 1);
    return false;
  });
}

const problems = [];
const reported = tools.flatMap(({ command: [name, ...args], reports }) => {
  const { stdout, stderr } = spawnSync(join(bin, name), args, {
    cwd: here,
    encoding: "utf8",
  });
  const lines = stdout ? reports(stdout) : [];
  if (lines.length === 0) {
    problems.push(`${name} は規則を 1 つも報告しなかった\n${stderr ?? ""}`);
  }
  return lines.map((line) => `${name} ${line}`);
});
const expected = readFileSync(join(here, "expected.txt"), "utf8")
  .trimEnd()
  .split("\n");

problems.push(
  ...subtract(expected, reported).map((line) => `報告されない: ${line}`),
  ...subtract(reported, expected).map((line) => `expected.txt にない: ${line}`),
);

for (const problem of problems) console.log(`NG: ${problem}`);
if (problems.length === 0) {
  console.log(`OK: ${reported.length} 件の違反がすべて報告された`);
}
process.exitCode = problems.length === 0 ? 0 : 1;
