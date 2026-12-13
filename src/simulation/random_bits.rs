//! rand_in の値を決める関数。値は（シード, stream, tick）だけで決まる。
//!
//! 乱数生成器の状態を tick ごとに進めず、ハッシュ関数で値を決める。tick 番号だけで値が決まるので、
//! generator の `value_at(tick)` と同じく再現でき、`Clone`・`run_steps` の分割の仕方・シードの変更時期に左右されない。
//!
//! 環境（native / wasm32）で値を変えないよう、固定幅の u64 / i32 の演算と `to_le_bytes` だけを使い、
//! usize や std のハッシュ（SipHash のキーは実行ごとに変わる）、HashMap の順序は使わない。
//! 関数・定数は値の仕様の一部（変えると同じシードの結果が変わる）なので、golden test で固定する。
//! 公開の契約にはしない（クレートの中だけで使う）。

use crate::circuit::Pos;

/// 既定のシード。CLI・リソーステストはこの値で動く。
pub const DEFAULT_RANDOM_SEED: u64 = 0;

/// SplitMix64 の増分。
const GAMMA: u64 = 0x9E37_79B9_7F4A_7C15;

/// FNV-1a 64 の初期値と乗数。
const FNV_OFFSET: u64 = 0xCBF2_9CE4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01B3;

/// SplitMix64 の出力関数（finalizer）。
fn mix64(mut z: u64) -> u64 {
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// コンポーネントの識別子。FNV-1a 64 で（パスのバイト列, 0xFF, x の LE 4 バイト, y の LE 4 バイト）をハッシュする。
/// 0xFF は UTF-8 に現れないので、パスと座標の境界が一意になる。
pub(crate) fn stream_id(instance: &str, pos: Pos) -> u64 {
    let bytes = instance
        .bytes()
        .chain([0xFF])
        .chain(pos.x.to_le_bytes())
        .chain(pos.y.to_le_bytes());
    bytes.fold(FNV_OFFSET, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(FNV_PRIME)
    })
}

/// 系列ごとの鍵。シードを変えたときだけ計算し直す。
pub(crate) fn stream_key(seed: u64, stream: u64) -> u64 {
    mix64(seed ^ mix64(stream))
}

/// tick の値。鍵を初期状態とする SplitMix64 の t+1 番目の出力の最上位ビット。
pub(crate) fn random_bit(key: u64, tick: u64) -> bool {
    mix64(key.wrapping_add(tick.wrapping_add(1).wrapping_mul(GAMMA))) >> 63 == 1
}

#[cfg(test)]
#[path = "random_bits_tests.rs"]
mod random_bits_tests;
