use crate::circuit::Pos;
use crate::simulation::random_bits::{DEFAULT_RANDOM_SEED, random_bit, stream_id, stream_key};

fn bits(key: u64, ticks: u64) -> Vec<bool> {
    (0..ticks).map(|tick| random_bit(key, tick)).collect()
}

/// 2 つの系列の一致率。
fn agreement(a: u64, b: u64, ticks: u64) -> f64 {
    let same = (0..ticks)
        .filter(|&t| random_bit(a, t) == random_bit(b, t))
        .count();
    same as f64 / ticks as f64
}

/// 値は仕様の一部（同じシードなら同じ値）。関数・定数を変えると値が変わることに気づくため固定する。
/// 期待値は独立に書いた Python の実装（SplitMix64 / FNV-1a 64）で計算した。
#[test]
fn golden_values_are_fixed() {
    let stream = stream_id("", Pos::new(0, 0));
    assert_eq!(stream, 0x2032_DD64_3620_252E);
    let key = stream_key(DEFAULT_RANDOM_SEED, stream);
    assert_eq!(key, 0xD680_1EB6_FC80_CFB2);
    let expected: Vec<bool> = "01010001001000100100110010011100"
        .chars()
        .map(|c| c == '1')
        .collect();
    assert_eq!(bits(key, 32), expected);
}

#[test]
fn ratio_of_true_is_about_half() {
    let key = stream_key(DEFAULT_RANDOM_SEED, stream_id("", Pos::new(0, 0)));
    let ticks = 100_000;
    let ones = (0..ticks).filter(|&t| random_bit(key, t)).count();
    let ratio = ones as f64 / ticks as f64;
    assert!((0.49..=0.51).contains(&ratio), "ratio = {ratio}");
}

/// 隣接する座標・別のパス・別のシードの系列は、ほぼ独立（一致率が 1/2 付近）。
#[test]
fn streams_are_roughly_independent() {
    let seed = DEFAULT_RANDOM_SEED;
    let key =
        |instance: &str, x: i32, seed: u64| stream_key(seed, stream_id(instance, Pos::new(x, 0)));
    let pairs = [
        (key("", 0, seed), key("", 1, seed)),
        (key("a", 0, seed), key("b", 0, seed)),
        (key("", 0, seed), key("", 0, seed + 1)),
    ];
    for (a, b) in pairs {
        let rate = agreement(a, b, 1_000);
        assert!((0.45..=0.55).contains(&rate), "agreement = {rate}");
    }
}

/// パスと座標の境界は 0xFF で区切るので、パスの違いと座標の違いが同じ識別子にならない。
#[test]
fn stream_id_distinguishes_path_and_position() {
    let ids = [
        stream_id("", Pos::new(0, 0)),
        stream_id("a", Pos::new(0, 0)),
        stream_id("", Pos::new(1, 0)),
        stream_id("", Pos::new(0, 1)),
        stream_id("a/b", Pos::new(0, 0)),
        stream_id("ab", Pos::new(0, 0)),
    ];
    let unique: std::collections::HashSet<_> = ids.iter().collect();
    assert_eq!(unique.len(), ids.len());
}
