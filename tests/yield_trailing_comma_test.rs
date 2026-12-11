use assert_cmd::Command;

// Prism rejects a trailing comma in `yield` arguments, which Ruby 4.0 accepts. rubyfmt
// blanks those commas out before parsing, so these inputs must format rather than fail.

fn format_stdin(input: &str) -> assert_cmd::assert::Assert {
    Command::cargo_bin("rubyfmt-main")
        .unwrap()
        .write_stdin(input)
        .assert()
}

#[test]
fn test_yield_single_line_trailing_comma_is_formatted() {
    format_stdin("def r\n  yield(1,)\nend\n")
        .stdout("def r\n  yield(1)\nend\n")
        .success();
}

#[test]
fn test_yield_splat_trailing_comma_is_formatted() {
    format_stdin("def r\n  yield(*a,)\nend\n")
        .stdout("def r\n  yield(*a)\nend\n")
        .success();
}

#[test]
fn test_yield_multi_line_trailing_comma_is_formatted() {
    format_stdin("def r\n  yield(\n    1,\n    2,\n  )\nend\n")
        .stdout("def r\n  yield(\n    1,\n    2\n  )\nend\n")
        .success();
}

#[test]
fn test_yield_without_trailing_comma_is_unchanged() {
    format_stdin("def r\n  yield(1, 2)\nend\n")
        .stdout("def r\n  yield(1, 2)\nend\n")
        .success();
}

#[test]
fn test_other_syntax_errors_still_fail_alongside_yield_commas() {
    format_stdin("def r\n  yield(1,)\n  x = 1 +\nend\n")
        .stdout("")
        .code(1)
        .failure();
}
