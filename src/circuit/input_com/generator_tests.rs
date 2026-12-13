use crate::base::CircuitError;
use crate::circuit::{Generator, Pos};

#[test]
fn value_at_non_loop_holds_last_value() {
    let generator = Generator::new(Pos::new(0, 0), vec![true, false], false).unwrap();

    assert!(generator.value_at(0));
    assert!(!generator.value_at(1));
    assert!(!generator.value_at(2));
    assert!(!generator.value_at(10));
}

#[test]
fn value_at_loop_repeats_pattern() {
    let generator = Generator::new(Pos::new(0, 0), vec![true, false], true).unwrap();

    assert!(generator.value_at(0));
    assert!(!generator.value_at(1));
    assert!(generator.value_at(2));
    assert!(!generator.value_at(3));
}

#[test]
fn value_at_loop_is_correct_across_u32_max_boundary() {
    // wasm32 では `tick as usize` で上位ビットが切り捨てられる。u32::MAX % 3 = 0
    let generator = Generator::new(Pos::new(0, 0), vec![true, false, true], true).unwrap();

    assert!(generator.value_at(u64::from(u32::MAX)));
    assert!(!generator.value_at(u64::from(u32::MAX) + 1));
    assert!(generator.value_at(u64::from(u32::MAX) + 2));
}

#[test]
fn value_at_non_loop_saturates_at_last_beyond_u32_max() {
    let generator = Generator::new(Pos::new(0, 0), vec![true, false], false).unwrap();

    assert!(!generator.value_at(u64::from(u32::MAX)));
    assert!(!generator.value_at(u64::from(u32::MAX) + 1));
}

/// 修正前は空パターンを受理し、loop なら `% 0`、非 loop なら `len - 1` のアンダーフローで panic していた。
#[test]
fn new_rejects_empty_pattern() {
    let err =
        Generator::new(Pos::new(3, 4), Vec::new(), true).expect_err("must reject empty pattern");
    assert!(matches!(err, CircuitError::EmptyGeneratorPattern(pos) if pos == Pos::new(3, 4)));
}
