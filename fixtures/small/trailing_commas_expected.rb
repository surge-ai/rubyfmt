class TrailingCommas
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
    spaced = { a: 1 }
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
    lambda = ->(x) { x }
    other = ->(x) { x }
  end
end
