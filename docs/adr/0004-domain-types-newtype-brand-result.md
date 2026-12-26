# ADR-0004: ドメインの知識を newtype、branded type、Result で表す

- 状態: 採用。branded type の生成と、型アサーションの例外の範囲は ADR-0019 で確かめて定めた。コンストラクタの名前は ADR-0023 で `try_new` に改めた
- 日付: 2026-12-25

## 背景

SLO Lab は秒、ミリ秒、割合、パーセント、件数、毎秒の件数を扱う。どれも素の数値で持つと、取り違えてもコンパイルが通る。99.95 を割合として渡す誤りは、結果を黙って壊す。

入力は 2 か所から来る。画面のフォームと、共有された URL である。どちらも信用できない。

## 決定

### 値は専用の型で持つ

Rust では、意味の違う値ごとに newtype を作る。中身の field は非公開にし、作る手段は検証つきの関数だけにする。

```rust
pub struct Ratio(f64);

impl Ratio {
	pub fn new(value: f64) -> Result<Ratio, ModelError> { /* 0 以上 1 以下だけを通す */ }
	pub fn get(self) -> f64 { self.0 }
}
```

TypeScript では branded type にする。型は Rust から生成し、brand を付けられるのは検証する型ガードだけにする。`as` で brand を付けない。

```ts
export type Ratio = number & { readonly __brand: "Ratio" };
```

### 失敗は戻り値で返す

- Rust のコアは `Result<T, E>` を返す。`E` は呼び出し側が分岐できる `enum` にする。`unwrap`、`expect`、`panic!`、添字アクセスは lint で禁止する。
- TypeScript の `domain` は次の型を返す。`throw` は lint で禁止する。

```ts
export type Result<T, E> =
	| { readonly kind: "ok"; readonly value: T }
	| { readonly kind: "err"; readonly error: E };
```

- 分岐は `kind` の `switch` で書き、網羅していなければ lint が落とす。

### 検証は境界で 1 回だけ行う

- 検証の規則を持つのは Rust だけである。TypeScript に同じ規則を書かない。
- 画面は、入力途中の値を検証前の型 (素の `number` と `string`) で持つ。エンジンに渡すと、Rust が parse して `Result` を返す。成功した値だけが branded type になる。
- parse は最初の誤りで止まらない。誤りをすべて集めて、項目の場所と一緒に返す。
- 境界を越えたあとの内側では、再検証しない。

### 型は Rust から生成する

- 境界を渡る型は `crates/wasm` に置き、`ts-rs` で TypeScript の型を `web/src/generated/` に出力する。
- newtype は `#[ts(type = "...")]` で branded type として出力する。
- 生成したファイルは commit する。CI で再生成し、差分があれば落とす。
- TypeScript 側で JSON を型に読み替えるのは `engine` の 1 か所だけにする。

## 理由

- 取り違えを実行時ではなくコンパイル時に止められる。
- 検証の規則が 1 か所にあるので、Rust と TypeScript で判定が食い違わない。
- 誤りを全部返すと、利用者は 1 回の操作ですべての入力欄を直せる。
- 戻り値で失敗を返すと、呼び出し側が失敗を無視できない。Wasm の中の panic は、画面からは原因の分からない停止になる。

## 捨てた案

- TypeScript 側に `zod` などのスキーマを置く。Rust の型と並行する定義を手で保つことになる。
- `serde` の `try_from` で deserialize と検証を兼ねる。型の定義は 1 組で済むが、最初の誤りで止まる。コアの crate が `serde` に依存する。
- TypeScript の `Result` にライブラリを使う。10 行で書ける型のために依存を増やさない。

## 影響

- 境界を渡る型と、コアの型の 2 組を持つ。その間の変換を `crates/wasm` に書く。
- TypeScript は生成した型を読むだけで、`Ratio` を自分で作れない。画面で値を計算したいときは、エンジンに計算させる。

## 確認

- 実行して確認。TypeScript 6.0.3 と typescript-eslint 8.77.0 で、`n as Ratio` を `consistent-type-assertions` が検出した。型ガード `(n): n is Ratio` を通した値は検出されなかった。
- 文書で確認。`ts-rs` 12.0.1 は `#[ts(type = "..")]` と `#[ts(as = "..")]` を持ち、`cargo test` で型を出力する。
- 未確認。`ts-rs` が newtype を branded type として出力できることは走らせていない。土台を作る段階で、1 つの newtype について生成結果を確かめる。
- 未確認。取り違えがコンパイルエラーになることは、Rust では doctest の `compile_fail`、TypeScript では `expectTypeOf` で確かめる。
