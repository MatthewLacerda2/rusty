use crate::session::Session;

#[test]
fn the_switch_is_on_until_set_and_takes_only_a_boolean() {
    let s = Session::new("").expect("an empty session boots");
    let read = || s.eval("return Debug.GetHardwareRays()").unwrap();
    assert_eq!(read(), "true");
    s.eval("Debug.SetHardwareRays(false)").unwrap();
    for bad in ["", "nil", "1", "'true'"] {
        let line = format!("Debug.SetHardwareRays({bad})");
        let err = s.eval(&line).expect_err(&line);
        assert!(err.contains("must be true or false"), "{line}: {err}");
    }
    assert_eq!(read(), "false", "a refused value changes nothing");
}
