/// How one check of a view came out (docs/design/specs/genui-views.md §4).
enum ViewCheckLevel {
  /// Passed.
  ok,

  /// Drawn, with a placeholder or without an effect.
  warn,

  /// The document is refused or a part cannot work.
  bad,
}
