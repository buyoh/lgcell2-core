use super::*;

#[test]
fn accepts_integers_in_i32_range() {
    for (x, y, expected) in [
        (0.0, -0.0, Pos::new(0, 0)),
        (3.0, -4.0, Pos::new(3, -4)),
        (
            f64::from(i32::MIN),
            f64::from(i32::MAX),
            Pos::new(i32::MIN, i32::MAX),
        ),
    ] {
        assert_eq!(pos_from_js(x, y).unwrap(), expected, "({x}, {y})");
    }
}

/// 以前は ToInt32 でラップ・切り捨てされ、別のセルに当たっていた値。
#[test]
fn rejects_values_not_representable_as_i32() {
    for value in [
        4294967296.0, // 2^32（ToInt32 で 0）
        2147483648.0,
        -2147483649.0,
        0.5,
        -0.5,
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
    ] {
        for (x, y) in [(value, 0.0), (0.0, value)] {
            let err = pos_from_js(x, y).unwrap_err();
            assert_eq!(err.code(), "invalid-coordinate", "({x}, {y})");
            assert_eq!(err.info().pos, None);
        }
    }
}

#[test]
fn message_shows_given_values() {
    let message = |x, y| pos_from_js(x, y).unwrap_err().to_string();
    assert!(message(4294967296.0, -1.0).contains("(4294967296, -1)"));
    assert!(message(f64::NAN, 1e300).contains("(NaN, 1e300)"));
}
