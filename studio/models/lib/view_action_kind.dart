/// The actions Studio runs for a view (docs/design/specs/genui-views.md
/// §3.1), by the event name a document gives them; any other name is
/// refused.
enum ViewActionKind {
  /// `wyrm.set {key, value}`.
  set('wyrm.set'),

  /// `wyrm.invoke {key, action, args?}`.
  invoke('wyrm.invoke'),

  /// `wyrm.open {page, params}`.
  open('wyrm.open');

  const ViewActionKind(this.wire);

  /// The event name in a document.
  final String wire;

  /// The action named [name]; null for a name Studio does not run.
  static ViewActionKind? fromWire(String name) =>
      values.where((k) => k.wire == name).firstOrNull;
}
