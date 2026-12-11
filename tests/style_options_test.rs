//! Style options. Each option is off by default, so the default output matches upstream.

use assert_cmd::Command;

fn format_stdin(args: &[&str], input: &str) -> String {
    let output = Command::cargo_bin("rubyfmt-main")
        .unwrap()
        .args(args)
        .write_stdin(input)
        .output()
        .unwrap();
    assert!(output.status.success(), "rubyfmt failed: {:?}", output);
    String::from_utf8(output.stdout).unwrap()
}

const TRAILING_COMMAS_INPUT: &str = r#"class TrailingCommas
  def run(...)
    list = [
      1,
      2
    ]
    single = [1, 2,
      3]
    hash = {
      a: 1,
      b: 2
    }
    empty = {}
    foo(
      1,
      key: 2
    )
    foo(
      1,
      ...
    )
    foo(
      1,
      &blk
    )
    foo(
      x,
      y
    ) { |z| z }
    baz (
      1
    )
    super(
      1,
      2
    )
    yield(
      1,
      2
    )
    return a,
      b
  end
end
"#;

const TRAILING_COMMAS_OUTPUT: &str = r#"class TrailingCommas
  def run(...)
    list = [
      1,
      2,
    ]
    single = [
      1,
      2,
      3,
    ]
    hash = {
      a: 1,
      b: 2,
    }
    empty = {}
    foo(
      1,
      key: 2,
    )
    foo(
      1,
      ...
    )
    foo(
      1,
      &blk
    )
    foo(
      x,
      y,
    ) { |z| z }
    baz(
      1,
    )
    super(
      1,
      2,
    )
    yield(
      1,
      2
    )
    return [
      a,
      b,
    ]
  end
end
"#;

#[test]
fn trailing_commas_are_added_with_the_flag() {
    assert_eq!(
        format_stdin(&["--trailing-commas"], TRAILING_COMMAS_INPUT),
        TRAILING_COMMAS_OUTPUT
    );
}

#[test]
fn trailing_commas_are_off_by_default() {
    let out = format_stdin(&[], TRAILING_COMMAS_INPUT);
    assert!(
        !out.contains("2,\n    ]"),
        "unexpected trailing comma:\n{out}"
    );
    assert!(
        out.contains("      2\n    ]"),
        "expected no trailing comma:\n{out}"
    );
}

#[test]
fn trailing_commas_output_is_idempotent() {
    assert_eq!(
        format_stdin(&["--trailing-commas"], TRAILING_COMMAS_OUTPUT),
        TRAILING_COMMAS_OUTPUT
    );
}

const SPACED_HASH_INPUT: &str = "e = {a: 1}\nf = {}\ncase h\nin {name: n}\n  1\nend\n";

#[test]
fn spaced_hash_braces_are_added_with_the_flag() {
    assert_eq!(
        format_stdin(&["--spaced-hash-braces"], SPACED_HASH_INPUT),
        "e = { a: 1 }\nf = {}\ncase h\nin { name: n }\n  1\nend\n"
    );
}

#[test]
fn spaced_hash_braces_are_off_by_default() {
    assert_eq!(
        format_stdin(&[], SPACED_HASH_INPUT),
        "e = {a: 1}\nf = {}\ncase h\nin {name: n}\n  1\nend\n"
    );
}

const LAMBDA_INPUT: &str = "l = -> (x) { x }\nm = ->(y) do\n  y\nend\n";

#[test]
fn compact_lambda_params_are_compact_with_the_flag() {
    assert_eq!(
        format_stdin(&["--compact-lambda-params"], LAMBDA_INPUT),
        "l = ->(x) { x }\nm = ->(y) do\n  y\nend\n"
    );
}

#[test]
fn compact_lambda_params_are_off_by_default() {
    assert_eq!(
        format_stdin(&[], LAMBDA_INPUT),
        "l = -> (x) { x }\nm = -> (y) do\n  y\nend\n"
    );
}
