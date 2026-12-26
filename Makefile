.DEFAULT_GOAL := help
.NOTPARALLEL:
.PHONY: help check \
	rust rust-fmt rust-lint rust-test rust-deny rust-canary \
	web web-gen web-gen-write web-fmt web-lint web-typecheck web-arch web-test web-canary \
	e2e e2e-test

export WASM_PACK_CACHE ?= $(CURDIR)/.wasm-pack-cache
export PLAYWRIGHT_BROWSERS_PATH ?= $(CURDIR)/.playwright-browsers

WASM := web/wasm/slo_wasm_bg.wasm

help: ## この一覧を出す
	@awk 'BEGIN {FS = ":.*## "} /^[a-z0-9-]+:.*## / {printf "  %-14s %s\n", $$1, $$2}' $(MAKEFILE_LIST)

check: rust web e2e ## すべての検査を走らせる

rust: rust-fmt rust-lint rust-test rust-deny rust-canary ## Rust の検査をすべて走らせる。CI の rust job はこれを呼ぶ

rust-fmt: ## 整形されているかを確かめる
	cargo fmt --all --check

rust-lint: ## clippy をかける。警告も失敗にする
	cargo clippy --all-targets --locked -- -D warnings

rust-test: ## テストを走らせる
	cargo test --locked

rust-deny: ## 依存の版の重複、ライセンス、取得元を確かめる
	cargo deny check bans licenses sources

rust-canary: ## わざと破った規則が、すべて報告されることを確かめる
	python3 canary/rust/check.py

web: web-gen web-fmt web-lint web-typecheck web-arch web-test web-canary ## web の検査をすべて走らせる。CI の web job はこれを呼ぶ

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

web-canary: ## わざと破った規則が、すべて報告されることを確かめる
	cd web && node canary/check.js

e2e: e2e-test ## ビルドした画面の検査をすべて走らせる。CI の e2e job はこれを呼ぶ

e2e-test: $(WASM) ## 画面をビルドしてブラウザで開き、表示を確かめる
	cd web && node_modules/.bin/vite build
	cd web && node_modules/.bin/playwright test --config playwright.config.ts
