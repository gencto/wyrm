import 'package:wyrm_core/wyrm_core.dart' show WireName, wireByName;

/// A call on the window channel between Studio's main engine and a
/// project's preview window (docs/studio.md §7.9).
enum PreviewCall implements WireName {
  /// The preview asks the main engine for its handoff; the argument is
  /// the project's id.
  handoff('handoff'),

  /// The main engine tells a preview that its window closed, or the
  /// session ended: it lets the session go.
  stop('stop'),

  /// The main engine hands a preview its project again, edited in the
  /// views lab; never the session.
  project('project'),

  /// A preview asks the main engine to keep its window in focus or to let
  /// it go (its header's menu); the argument is a `PreviewFocus`.
  focus('focus');

  const PreviewCall(this.wire);

  /// The method's name on the channel.
  @override
  final String wire;

  static PreviewCall? fromWire(String s) => wireByName(values, s);
}
