use crate::base::CircuitError;
use crate::circuit::{Pos, Tester};

#[test]
fn expected_at_non_loop_returns_none_after_pattern_end() {
    let tester = Tester::new(Pos::new(1, 0), vec![Some(true), Some(false)], false).unwrap();

    assert_eq!(tester.expected_at(0), Some(true));
    assert_eq!(tester.expected_at(1), Some(false));
    assert_eq!(tester.expected_at(2), None);
}

#[test]
fn expected_at_loop_repeats_pattern() {
    let tester = Tester::new(Pos::new(1, 0), vec![Some(true), None, Some(false)], true).unwrap();

    assert_eq!(tester.expected_at(0), Some(true));
    assert_eq!(tester.expected_at(1), None);
    assert_eq!(tester.expected_at(2), Some(false));
    assert_eq!(tester.expected_at(3), Some(true));
}
/// 修正前は空パターンを受理し、loop なら `expected_at` が `% 0` で panic していた。
#[test]
fn new_rejects_empty_expected() {
    let err = Tester::new(Pos::new(3, 4), Vec::new(), true).expect_err("must reject empty pattern");
    assert!(matches!(
        err,
        CircuitError::EmptyTesterPattern { pos, ref instance } if pos == Pos::new(3, 4) && instance.is_empty()
    ));
    assert_eq!(err.pos(), Some(Pos::new(3, 4)));
}

/// 修正前は空パターンのエラーにインスタンスのローカル座標を入れ、pos がルートの座標として
/// 誤って解釈されていた。インスタンスを指すときは pos を返さない。
#[test]
fn in_instance_rejects_empty_expected_without_root_pos() {
    let err = Tester::in_instance("a".into(), Pos::new(3, 4), Vec::new(), false)
        .expect_err("must reject empty pattern");
    assert!(matches!(
        err,
        CircuitError::EmptyTesterPattern { ref instance, .. } if instance == "a"
    ));
    assert_eq!(err.pos(), None);
}
