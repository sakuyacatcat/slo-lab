.DEFAULT_GOAL := help
.NOTPARALLEL:
.PHONY: help check \
	rust rust-fmt rust-lint rust-test rust-deny rust-canary fixtures-write \
	web web-gen web-gen-write web-fmt web-lint web-typecheck web-arch web-test web-canary \
	web-size e2e e2e-test e2e-deployed web-build \
	issue issue-forms issue-forms-write issue-canary \
	scheduled scheduled-rest scheduled-pbt scheduled-rust-pbt scheduled-rust-mutants scheduled-rust-advisories scheduled-web-audit

export WASM_PACK_CACHE ?= $(CURDIR)/.wasm-pack-cache
export PLAYWRIGHT_BROWSERS_PATH ?= $(CURDIR)/.playwright-browsers

WASM := web/wasm/slo_wasm_bg.wasm

help: ## この一覧を出す
	@awk 'BEGIN {FS = ":.*## "} /^[a-z0-9-]+:.*## / {printf "  %-26s %s\n", $$1, $$2}' $(MAKEFILE_LIST)

check: rust web e2e issue ## すべての検査を走らせる

rust: rust-fmt rust-lint rust-test rust-deny rust-canary ## Rust の検査をすべて走らせる。CI の rust job はこれを呼ぶ

rust-fmt: ## 整形されているかを確かめる
	cargo fmt --all --check

rust-lint: ## clippy をかける。警告も失敗にする
	cargo clippy --all-targets --locked -- -D warnings

rust-test: ## テストを走らせる
	cargo test --locked

fixtures-write: ## fixtures/spec の既定の構成と、fixtures/check、fixtures/sim、fixtures/assess、fixtures/batch を書き直す。検査ではない
	WRITE_FIXTURES=1 cargo test --locked --package slo-wasm --test parse_spec -- テンプレートの既定の構成
	WRITE_FIXTURES=1 cargo test --locked --package slo-wasm --test check -- 判定表の構成と_fixtures
	WRITE_FIXTURES=1 cargo test --locked --package slo-wasm --test simulate -- 入力と応答が_fixtures
	WRITE_FIXTURES=1 cargo test --locked --package slo-wasm --test assess -- 入力と応答が_fixtures
	WRITE_FIXTURES=1 cargo test --locked --package slo-wasm --test batch -- fixtures_batch

rust-deny: ## 依存の版の重複、ライセンス、取得元を確かめる
	cargo deny check bans licenses sources

rust-canary: ## わざと破った規則が、すべて報告されることを確かめる
	python3 canary/rust/check.py

web: web-gen web-fmt web-lint web-typecheck web-arch web-test web-size web-canary ## web の検査をすべて走らせる。CI の web job はこれを呼ぶ

$(WASM): Cargo.toml Cargo.lock rust-toolchain.toml $(wildcard crates/*/Cargo.toml) $(shell find crates/*/src -name '*.rs')
	wasm-pack build crates/wasm --target web --no-opt --no-pack --out-dir ../../web/wasm -- --locked

# Rust の型を、引数のディレクトリに TypeScript で書き出す。
define generate-types
	rm -rf $(1)
	cargo run --quiet --locked --package slo-wasm --example generate-types -- $(1)
	cd web && node_modules/.bin/prettier --write --log-level warn --no-config --no-editorconfig ../$(1)
endef

web-gen: ## Rust の型から作り直した TypeScript の型が、web/src/generated と一致することを確かめる
	$(call generate-types,target/generated-types)
	@diff -r target/generated-types web/src/generated \
		|| { echo 'NG: web/src/generated が Rust の型と違う。make web-gen-write で書き直して commit する'; exit 1; }

web-gen-write: ## web/src/generated を Rust の型から書き直す。検査ではない
	$(call generate-types,web/src/generated)

# どの道具にも設定のファイルを名指しで渡す。渡さないと、下のディレクトリに置いた設定が優先される。

web-fmt: ## 整形されているかを確かめる
	cd web && node_modules/.bin/prettier --check --no-config --no-editorconfig .

web-lint: $(WASM) ## ESLint をかける。警告も失敗にする
	cd web && node_modules/.bin/eslint --config eslint.config.js --max-warnings 0 .

web-typecheck: $(WASM) ## 型を検査する
	cd web && node_modules/.bin/tsc --project tsconfig.json

web-arch: $(WASM) ## ディレクトリの間の依存の向きと、循環がないことを確かめる
	cd web && node_modules/.bin/depcruise --config .dependency-cruiser.cjs src e2e

web-test: $(WASM) ## テストを走らせる
	cd web && node_modules/.bin/vitest run --config vitest.config.ts

# 配る Wasm は、この検査と同じファイルである。上限は ADR-0051 にある。
WASM_LIMIT ?= 500000

web-size: $(WASM) ## Wasm の gzip 後の大きさが、上限 (500 kB) 以下であることを確かめる
	@size=$$(gzip -9 -c $(WASM) | wc -c); echo "Wasm の gzip 後の大きさ: $$size バイト (上限 $(WASM_LIMIT) バイト)"; test "$$size" -le "$(WASM_LIMIT)"

web-canary: ## わざと破った規則が、すべて報告されることを確かめる
	cd web && node canary/check.js

e2e: e2e-test ## ビルドした画面の検査をすべて走らせる。CI の e2e job はこれを呼ぶ

web-build: $(WASM) ## 配るファイルを web/dist に作る。Pages の workflow はこれを呼ぶ
	cd web && node_modules/.bin/vite build
	python3 web/licenses.py > web/dist/licenses.txt

e2e-test: web-build ## 画面をビルドしてブラウザで開き、表示を確かめる
	cd web && node_modules/.bin/playwright test --config playwright.config.ts

# 検査ではない。公開した URL を E2E_BASE_URL に渡して、Pages の workflow が配信のあとに呼ぶ。
e2e-deployed: ## 公開した画面をブラウザで開き、動くことと、転送する量を確かめる
	cd web && node_modules/.bin/playwright test --config playwright.config.ts

issue: issue-forms issue-canary ## issue の道具の検査をすべて走らせる。CI の issue job はこれを呼ぶ

issue-forms: ## 定義の表から作り直した issue forms が、.github/ISSUE_TEMPLATE と一致することを確かめる
	rm -rf target/issue-forms
	python3 issue/tool.py forms target/issue-forms
	@diff -r target/issue-forms .github/ISSUE_TEMPLATE \
		|| { echo 'NG: .github/ISSUE_TEMPLATE が issue/kinds.json と違う。make issue-forms-write で書き直して commit する'; exit 1; }

issue-forms-write: ## .github/ISSUE_TEMPLATE を定義の表から書き直す。検査ではない
	rm -rf .github/ISSUE_TEMPLATE
	python3 issue/tool.py forms .github/ISSUE_TEMPLATE

issue-canary: ## わざと壊した表と下書きの誤りが、すべて報告されることを確かめる
	python3 issue/canary/check.py

# 時刻、乱数、外部のデータベースで結果が変わる検査と、時間のかかる検査。check には入れない (ADR-0005)。

# workflow は変異テストだけを別の job に分ける (ADR-0027)。変異テスト以外の検査は scheduled-rest に足す。
scheduled: scheduled-rest scheduled-rust-mutants ## 定期実行の検査をすべて走らせる

scheduled-rest: scheduled-pbt scheduled-rust-pbt scheduled-rust-advisories scheduled-web-audit ## 変異テスト以外の定期実行の検査を走らせる。scheduled の workflow の rest job はこれを呼ぶ

# 落ちた seed は VITE_FC_SEED で渡すと再現できる。
scheduled-pbt: ## web の性質テストを、実行ごとに変わる seed で、回数を増やして走らせる
	cd web && VITE_FC_SEED=$${VITE_FC_SEED:-$$(date +%s)} VITE_FC_NUM_RUNS=10000 \
		node_modules/.bin/vitest run --config vitest.config.ts $$(grep -rl '@fast-check/vitest' src)

# 落ちた seed は PROPTEST_RNG_SEED で渡すと再現できる。
scheduled-rust-pbt: ## Rust の性質テストを、実行ごとに変わる seed で、回数を増やして走らせる
	@seed=$${PROPTEST_RNG_SEED:-$$(date +%s)}; echo "PROPTEST_RNG_SEED=$$seed"; \
		PROPTEST_RNG_SEED=$$seed PROPTEST_CASES=10000 cargo test --locked --tests

# MUTANTS_SHARD=k/n を渡すと、変異を n 個に分けた k 番目 (0 から数える) だけを試す。渡さなければ全部を試す。
scheduled-rust-mutants: ## Rust のコードを 1 か所ずつ壊し、どれもテストが落ちることを確かめる
	cargo mutants $(if $(MUTANTS_SHARD),--shard $(MUTANTS_SHARD) --sharding round-robin)

scheduled-rust-advisories: ## Rust の依存に、公表された脆弱性がないことを確かめる
	cargo deny check advisories

scheduled-web-audit: ## web の依存に、公表された脆弱性がないことを確かめる
	cd web && npm audit
