/// A setting of Studio that a client of its MCP server may read and set
/// (ADR 0079): a closed list of what costs nothing to undo.
enum StudioSetting {
  theme('theme'),
  language('language'),

  /// The density the views lab draws pages at; a running project takes its
  /// density from its width.
  density('density'),

  /// The width of a side panel (`of` names the panel).
  panelWidth('panel_width'),

  /// Whether the preview window of a project (`of`) stays in front.
  previewInFront('preview_in_front');

  const StudioSetting(this.wire);

  /// Its name on the wire.
  final String wire;

  /// The setting named [wire], or null.
  static StudioSetting? fromWire(String wire) =>
      values.where((s) => s.wire == wire).firstOrNull;
}
