# ADR-0013: Rust の toolchain は rustup で入れ、版は rust-toolchain.toml が決める

- 状態: 採用
- 日付: 2026-12-26

## 背景

SLO Lab のエンジンは Rust で書く。開発機と CI の両方に Rust の toolchain が要る。lint の指摘は Rust の版で変わるので、開発機と CI で版がずれると、手元で通った変更が CI で落ちる。

開発機の道具は、開発者それぞれが自分の方法で管理している。このプロジェクトの最初の開発機は、dotfiles の Nix の設定で道具を入れている。

## 決定

- Rust の版を書く場所は、リポジトリ直下の `rust-toolchain.toml` だけにする。版は安定版の具体的な番号で書く。`rustfmt`、`clippy`、`wasm32-unknown-unknown` も同じファイルで指定する。
- toolchain は `rustup` が入れる。開発機でも CI でも、`rustup` が `rust-toolchain.toml` を読む。
- `rustup` 自体と、`cargo-deny` などの補助の道具をどう入れるかは、開発機ごとに任せる。最初の開発機では dotfiles の Nix の設定で入れる。
- `rustc`、`cargo`、`clippy`、`rustfmt` を `rustup` を通さずに入れない。`PATH` で `rustup` の proxy より前に来ると、`rust-toolchain.toml` が黙って無視される。
- プロジェクトに Nix の flake を置かない。

## 理由

- 版の定義が 1 か所なので、開発機と CI がずれない。Dependabot が `rust-toolchain.toml` の版を上げると、どちらも追従する。
- `rustup` は Rust の公式の入れ方で、CI の実行環境に最初から入っている。
- 開発機の環境管理をプロジェクトに持ち込まないので、Nix を使わない開発者も同じ手順で始められる。

## 捨てた案

- プロジェクトに flake を置き、`rust-toolchain.toml` から toolchain を作る。補助の道具の版まで固定できる。しかしリポジトリに Nix の定義が入り、Nix を使わない開発者には読まれないファイルになる。
- dotfiles で `rustc` と `cargo` を直接入れる。版が dotfiles 側で決まり、リポジトリの固定と無関係になる。

## 影響

- `cargo-deny` などの補助の道具の版は、開発機と CI で別々に決まる。CI は workflow に版を書いて固定する。合否の基準は CI に置く。
- toolchain の最初のダウンロードと、版が上がったあとのダウンロードは、開発者が `rustup toolchain install` で行う。
- 補助の道具の版のずれが問題になったら、道具だけを flake に移す案を新しい ADR で検討する。

## 確認

- 文書で確認。2026-12-26 時点の Rust の安定版は 1.101.0 である。`rust-toolchain.toml` はこの版を指定する。
- 文書で確認。Dependabot は `rust-toolchain.toml` の版の更新に対応する。
- 実行して確認。dotfiles の Nix の設定で `rustup` 1.29.0 を入れたあと、リポジトリの中で `rustc --version` が 1.101.0 を返した。`rustup show active-toolchain` は、`rust-toolchain.toml` による上書きだと表示した。`wasm32-unknown-unknown` も入っていた。
- 実行して確認。`rustup` が入るまでの検証は、Nix から一時的に取り出した Rust 1.97.1 で代えていた。その版の cargo は、1.101.0 の cargo が出す「使われていない宣言」の警告を出さなかった。版がずれると結果が変わる、という背景の主張はここで実際に起きた。
- 実行して確認。補助の道具の版は開発機と CI で違っている。`cargo-deny` は開発機が 0.20.2、CI が 0.22.3 である。この workspace では同じ結果だった。
