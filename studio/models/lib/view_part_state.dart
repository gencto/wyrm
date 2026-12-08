/// The state a rule of a view gives its part
/// (docs/design/specs/genui-views.md §3.4). A document names a state,
/// never a colour: the style guide colours it.
enum ViewPartState {
  /// In its range.
  normal('normal'),

  /// Running, on.
  on('on'),

  /// A warning.
  warn('warn'),

  /// A fault, an alarm.
  alarm('alarm'),

  /// Stopped, out of use.
  off('off');

  const ViewPartState(this.wire);

  /// The name in a document.
  final String wire;

  /// The state named [name]; null for a name that is none.
  static ViewPartState? fromWire(String name) =>
      values.where((s) => s.wire == name).firstOrNull;
}
