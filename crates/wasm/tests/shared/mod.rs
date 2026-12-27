use proptest::prelude::ProptestConfig;
use proptest::test_runner::RngSeed;

/// 環境変数 `PROPTEST_RNG_SEED` と `PROPTEST_CASES` は、この設定より優先される。
pub fn config() -> ProptestConfig {
    ProptestConfig {
        rng_seed: RngSeed::Fixed(20_261_225),
        failure_persistence: None,
        ..ProptestConfig::default()
    }
}
