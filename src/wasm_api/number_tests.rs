use super::steps_from_js;

/// 修正前は NaN と 2^32 が 0 に、−1 が 2^32−1 になっていた。
#[test]
fn steps_reject_values_that_are_not_u32() {
    assert_eq!(steps_from_js(0.0).ok(), Some(0));
    assert_eq!(steps_from_js(4294967295.0).ok(), Some(u32::MAX));
    for value in [-1.0, 4294967296.0, 1.5, f64::NAN, f64::INFINITY] {
        assert!(steps_from_js(value).is_err(), "{value}");
    }
}
