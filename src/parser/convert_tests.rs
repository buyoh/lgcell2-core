use super::{parse_expected_pattern, parse_pattern};

#[test]
fn parse_expected_pattern_returns_invalid_expected_pattern_char_error() {
    let err = parse_expected_pattern("10a").expect_err("must reject invalid expected pattern");
    assert!(matches!(
        err,
        crate::base::FormatError::InvalidExpectedPatternChar('a')
    ));
}

#[test]
fn parse_pattern_returns_invalid_pattern_char_error() {
    let err = parse_pattern("01a").expect_err("must reject invalid pattern char");
    assert!(matches!(
        err,
        crate::base::FormatError::InvalidPatternChar('a')
    ));
}

#[test]
fn parse_pattern_returns_error_for_first_invalid_char() {
    let err = parse_pattern("z10").expect_err("must reject invalid pattern char");
    assert!(matches!(
        err,
        crate::base::FormatError::InvalidPatternChar('z')
    ));
}
