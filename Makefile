.DEFAULT_GOAL := help
.NOTPARALLEL:
.PHONY: help check \
	rust rust-fmt rust-lint rust-test rust-deny rust-canary \
	web web-fmt web-lint web-typecheck web-arch web-test web-canary

help: ## この一覧を出す
	@awk 'BEGIN {FS = ":.*## "} /^[a-z-]+:.*## / {printf "  %-14s %s\n", $$1, $$2}' $(MAKEFILE_LIST)

check: rust web ## すべての検査を走らせる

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

web: web-fmt web-lint web-typecheck web-arch web-test web-canary ## web の検査をすべて走らせる。CI の web job はこれを呼ぶ

# どの道具にも設定のファイルを名指しで渡す。渡さないと、下のディレクトリに置いた設定が優先される。

web-fmt: ## 整形されているかを確かめる
	cd web && node_modules/.bin/prettier --check --no-config --no-editorconfig .

web-lint: ## ESLint をかける。警告も失敗にする
	cd web && node_modules/.bin/eslint --config eslint.config.js --max-warnings 0 .

web-typecheck: ## 型を検査する
	cd web && node_modules/.bin/tsc --project tsconfig.json

web-arch: ## ディレクトリの間の依存の向きと、循環がないことを確かめる
	cd web && node_modules/.bin/depcruise --config .dependency-cruiser.cjs src

web-test: ## テストを走らせる
	cd web && node_modules/.bin/vitest run --config vitest.config.ts

web-canary: ## わざと破った規則が、すべて報告されることを確かめる
	cd web && node canary/check.js
