# SLO Lab 構想メモ

> 2026-12-25 時点の構想メモの原文。設計の出発点として保存したもので、確定した仕様ではない。

なるほど。それなら、単なる分散システムのシミュレーターではなく、**SLOを起点としたシステムアーキテクチャの設計・検証ツール**にするのがよさそうです。

設計者がシステムに求める信頼性を定義し、それを満たすにはどのようなアーキテクチャ、リソース、障害対策が必要なのかを、定量的かつインタラクティブに理解できるサービスです。

形式検証も独立した機能ではなく、アーキテクチャの妥当性を裏付けるために利用します。

# **1. プロダクト構想：SLO Lab**

**Design systems with reliability guarantees.**

利用者は以下の流れでシステムを設計します。

**① Requirements**

ワークロード・SLO・データ整合性要件の定義

**② Architecture**

コンポーネント・依存関係・リソース・障害対策の設計

**③ Simulation**

負荷試験

障害注入

SLI計測

コスト推定

**④ Verification**

Safety

Liveness

障害耐性

反例探索

**⑤ Architecture Assessment**

SLO達成見込み・設計上の欠陥・改善案・トレードオフ

最終的には、「なぜこのシステムにこの構成が必要なのか」を説明できることを目指します。

# **2. ユースケース：Webアプリケーション**

例えば、以下の要求があったとします。

| 要求               | 目標            |
| ---------------- | ------------- |
| 平常時のリクエスト数       | 200 req/s     |
| ピーク時のリクエスト数      | 500 req/s     |
| Availability SLO | 99.95%        |
| Latency SLO      | 99%が300ms以内   |
| データ整合性           | 二重書き込み禁止      |
| 障害耐性             | 1インスタンスの停止を許容 |
| 評価期間             | 30日間          |

この要求に対して、アーキテクチャを構築していきます。

## **Web Application Designer**

簡易プロトタイプ

Incoming traffic

**200 req/s**

Application replicas

**3**

Database configuration

SinglePrimary + Standby

Fault injection

障害なし

App Server 1台停止

DB Primary停止

原子的な冪等性制御を有効化

現在の処理能力

# **300**

req/s

障害中の成功率

# **100.00%**

**設計評価**

App 1台停止時のピーク負荷処理

DB単一障害点の対策

現在の負荷に対する処理能力

二重書き込みの防止（モデル上）

各Appの処理能力を150 req/s、DBのフェイルオーバーを即時と仮定した簡易モデルです。期間全体のSLO達成や形式的な証明を意味するものではありません。

こうして構成を変えながら、リソース数や冗長化の必要性を理解できるようにします。

# **3. ユースケース：バッチアプリケーション**

バッチ処理では、Webアプリケーションとは異なるSLI・SLOが必要になります。

例えば、毎日生成されるデータを処理するETLパイプラインを想定します。

| 要求             | 目標               |
| -------------- | ---------------- |
| 入力データ量         | 100万レコード/日       |
| データ到着時刻        | 00:00            |
| Completion SLO | 99%の日で06:00までに完了 |
| Freshness SLO  | データ生成から6時間以内     |
| データ品質          | 欠損・重複なし          |
| 障害耐性           | Worker停止からの再開    |
| Replayability  | 再実行しても結果が変わらない   |

## **Batch Pipeline Designer**

Input records

**1,000,000**

Parallel workers

**3**

処理途中でWorker障害が発生

Checkpointから再開する

原子的な冪等書き込みを有効化

推定処理時間

# **3時間 35分**

6時間以内の処理完了（推定）

Checkpointによる再処理量の抑制

再実行時の重複防止（モデル上）

各Workerを30 records/s、固定オーバーヘッドを30分とした仮想モデルです。実測値や長期的なSLO達成確率ではありません。

これはDatabricksのLakeflow Jobsや、データパイプラインの設計・レビューにも応用できそうです。

# **4. SLOをどのように形式検証するか**

ここがこのプロジェクトの研究的に面白い部分です。

SLOには確率的な性質があるため、通常の不変条件検査だけでは十分ではありません。検証対象を以下の4種類に分けたいです。

| 検証対象          | 具体例              | 検証手法       |
| ------------- | ---------------- | ---------- |
| Safety        | データが重複しない        | 不変条件・モデル検査 |
| Liveness      | 受理したJobが最終的に完了する | 時相論理・モデル検査 |
| Timeliness    | Jobが6時間以内に完了する   | 時間付きモデル検査  |
| Probabilistic | 99.95%以上の可用性を満たす | 確率的モデル検査   |

## **Safety：悪いことが起きない**

例えば、同一リクエストが複数回コミットされないこと。

\\[ \Box(\forall r,\ \mathrm{commits}(r)\leq 1) \\]

## **Liveness：良いことがいつか起きる**

受理したJobが最終的に完了すること。

\\[ \Box(\mathrm{Accepted}\rightarrow \Diamond\mathrm{Completed}) \\]

ただし、永久に障害が続く場合などを除外するために、公平性や障害復旧に関する仮定が必要です。

## **Timeliness：時間制約を満たす**

受理したJobが6時間以内に完了すること。

\\[ \Box(\mathrm{Accepted}\rightarrow \Diamond\_{\leq 6h}\mathrm{Completed}) \\]

## **Probabilistic：確率的な要件を満たす**

受理したJobが6時間以内に完了する確率が99%以上であること。

\\[ P\_{\geq 0.99} \left[\Diamond^{\leq 6h}\mathrm{Completed}\right] \\]

ここまで扱えるようになると、単純なモデル検査器の範囲を超えて、確率的モデル検査（Probabilistic Model Checking）や時間付きモデル検査（Timed Model Checking）の領域に入っていきます。

もちろん、形式的に検証できるのは定義したモデルと仮定の範囲内です。実際のシステムのSLOを無条件で保証できるわけではありません。

# **5. どの程度SLOを満たせるのかを可視化する**

Webアプリケーションの場合、エラーバジェットの消費をシミュレーションする機能も欲しいです。

## **Error Budget Simulator**

30日間・時間ベースの可用性モデル

99.9%99.95%99.99%

許容停止時間

# **21.60分**

障害発生後の可用性

# **99.9769%**

累計停止時間

**10分**

Error budget consumed

46.3%

残りエラーバジェット

**11.60分**

実際のサービスでは、この消費量を以下のような障害イベントから計算します。

- デプロイ失敗
- インスタンス障害
- Availability Zone障害
- DBフェイルオーバー
- リトライストーム
- オートスケーリングの遅延
- 外部サービスの障害

リクエストベースのSLIについても別途計測できるようにします。

# **6. アーキテクチャの選択肢を比較する**

設計を評価するだけでなく、複数のアーキテクチャを比較できると実用性が高まります。

### **Architecture Comparison**

比較結果のイメージ（架空の数値）

|              | 構成A     | 構成B     | 構成C     |
| ------------ | ------- | ------- | ------- |
| App replicas | 2       | 3       | 5       |
| DB           | Single  | HA      | HA      |
| AZ           | 1       | 2       | 3       |
| 冪等性          | なし      | あり      | あり      |
| 推定可用性        | 99.82%  | 99.97%  | 99.995% |
| 月額コスト        | ¥15,000 | ¥32,000 | ¥58,000 |
| 99.95% SLO   |         |         |         |
| Safety検証     |         |         |         |

信頼性・コスト比較

構成Cの方が可用性は高いですが、要求を満たす最小コストの構成はBです。

将来的には、このような設計空間の探索を自動化できます。

数学的には、制約付き最適化問題として表現できます。

\\[ \underset{a\in Architectures}{\operatorname{minimize}} \quad Cost(a) \\]

subject to

\\[ \begin{aligned} Availability(a)&\geq 0.9995\\\ P(Latency(a)\leq300ms)&\geq0.99\\\ Safety(a)&=\mathrm{True} \end{aligned} \\]

**SLOを満たす最小コストのアーキテクチャを探索する**という機能です。

ここまで実現できると、Architecture Synthesis（アーキテクチャ合成）に近いものになります。

# **7. 内部エンジンの設計**

この構想なら、以下の4つのエンジンに分けたいです。

**Web UI**

Requirements Editor / Architecture Editor / Dashboard

**System Specification**

Topology / Workload / Fault Model / SLO / Properties

**Simulation Engine**

離散イベントシミュレーション

性能・可用性の推定

**Verification Engine**

状態空間・時相論理

安全性・活性の検証

**Reliability Engine**

確率モデル・障害率

信頼性の定量評価

**Optimization Engine**

制約付き最適化

アーキテクチャ探索

**Assessment Report**

SLI / SLO / Counterexample / Cost / Assumptions

システムの仕様は、GUIだけでなく宣言的なYAMLでも管理できるようにするとよいでしょう。

```
kind: WebApplication

workload:
  requests_per_second:
    normal: 200
    peak: 500

slo:
  window: 30d
  availability: 0.9995
  latency:
    threshold_ms: 300
    objective: 0.99

components:
  - name: api
    type: application
    replicas: 3
    capacity_per_replica: 150

  - name: database
    type: relational_database
    replicas: 2
    replication: synchronous

fault_model:
  max_simultaneous_app_failures: 1
  database_failover_seconds: 30
  network_partition: true

properties:
  safety:
    - no_duplicate_commits
    - no_lost_committed_data
  liveness:
    - eventual_request_completion

optimization:
  objective: minimize_cost
  adjustable:
    - api.replicas
    - database.replicas
```

YAMLをGitで管理できるようになれば、将来的にはCIでアーキテクチャ変更を検証することもできます。

# **8. 学んでおきたい理論**

このプロジェクトを実現するために、以下の分野を順次学ぶとよいです。

| 分野             | 利用目的            | 優先度 |
| -------------- | --------------- | --- |
| 状態遷移系          | システムの数学的モデル化    | 最優先 |
| モデル検査          | 不変条件・反例探索       | 最優先 |
| 離散イベントシミュレーション | 負荷・障害の再現        | 最優先 |
| 待ち行列理論         | レイテンシ・処理能力      | 高   |
| 信頼性工学          | MTBF・MTTR・冗長構成  | 高   |
| マルコフ連鎖         | 確率的な状態遷移        | 高   |
| 時相論理（LTL・CTL）  | Safety・Liveness | 高   |
| 時間付きオートマトン     | デッドラインの検証       | 中   |
| 確率的モデル検査       | SLOの確率的検証       | 中   |
| 制約最適化・SMT      | アーキテクチャ合成       | 将来  |

特に、Leanの学習と並行して、状態遷移系、待ち行列理論、マルコフ連鎖を勉強すると、それぞれの知識を一つのプロジェクトに集約できます。

# **9. MVPのスコープ**

最初から汎用的なアーキテクチャエディタを作ると、開発規模が大きくなりすぎます。

そこで、最初は2種類の固定テンプレートに限定します。

| 機能       | MVP                             |
| -------- | ------------------------------- |
| Webアプリ   | LB + App + DB                   |
| バッチアプリ   | Queue + Worker + Storage        |
| ワークロード   | 固定負荷・ピーク負荷                      |
| 障害モデル    | Crash・Timeout・Retry             |
| SLO      | Availability・Latency・Completion |
| シミュレーション | 離散イベント方式                        |
| 形式検証     | BFSによる有限状態モデル検査                 |
| 検証対象     | 冪等性・データ消失・障害耐性                  |
| 実行環境     | Rust / Wasm / GitHub Pages      |
| UI       | React / TypeScript              |

確率的モデル検査、汎用DSL、ドラッグ＆ドロップによる自由な構成設計、自動最適化は後から追加します。

今回、Webとバッチを共通のシステムモデルで扱う方針を提案しましたが、その抽象化が適切かどうかは、実際に両方のモデルを実装して確認する必要があります。

このプロジェクトの本質は、**要求工学・形式手法・SRE・システムアーキテクチャを統合すること**にあると思います。

単に「高可用性にするなら冗長化しましょう」と説明するのではなく、

「このワークロードとSLOに対して、この障害モデルを想定するなら、このアーキテクチャで十分である。ただし、データ整合性についてはこの不変条件を満たす必要がある」

と、定量的・論理的に説明できるツールです。

普段のアーキテクチャレビューや、データ基盤の信頼性設計にも還元できる、かなり良い個人開発テーマだと思います。
