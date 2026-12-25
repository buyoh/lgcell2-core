use super::{pos_from_js, steps_from_js};
use crate::circuit::Pos;

#[test]
fn coordinates_accept_the_whole_i32_range() {
    for (x, y) in [(0, 0), (-3, 7), (i32::MIN, i32::MAX)] {
        let pos = pos_from_js(f64::from(x), f64::from(y));
        assert_eq!(pos.ok(), Some(Pos::new(x, y)));
    }
}

/// 修正前は ToInt32 で別の座標（多くは 0）になっていた。
#[test]
fn coordinates_reject_values_that_are_not_i32() {
    let bad = [
        4294967296.0,
        2147483648.0,
        -2147483649.0,
        0.9,
        -0.5,
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
    ];
    for value in bad {
        assert!(pos_from_js(value, 0.0).is_err(), "x = {value}");
        assert!(pos_from_js(0.0, value).is_err(), "y = {value}");
    }
    let error = pos_from_js(0.9, 2.0).unwrap_err();
    assert_eq!(error.code(), "invalid-coordinate");
    assert!(error.to_string().contains("(0.9, 2)"), "{error}");
}

/// 修正前は NaN と 2^32 が 0 に、−1 が 2^32−1 になっていた。
#[test]
fn steps_reject_values_that_are_not_u32() {
    assert_eq!(steps_from_js(0.0).ok(), Some(0));
    assert_eq!(steps_from_js(4294967295.0).ok(), Some(u32::MAX));
    for value in [-1.0, 4294967296.0, 1.5, f64::NAN, f64::INFINITY] {
        assert!(steps_from_js(value).is_err(), "{value}");
    }
}
