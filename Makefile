.DEFAULT_GOAL := help
.NOTPARALLEL:
.PHONY: help check rust rust-fmt rust-lint rust-test rust-deny rust-canary

help: ## この一覧を出す
	@awk 'BEGIN {FS = ":.*## "} /^[a-z-]+:.*## / {printf "  %-12s %s\n", $$1, $$2}' $(MAKEFILE_LIST)

check: rust ## すべての検査を走らせる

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
