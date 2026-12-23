import 'package:material_ui/material_ui.dart' show ThemeMode;
import 'package:models/json_value.dart';
import 'package:models/panel_slot.dart';
import 'package:models/studio_setting.dart';
import 'package:models/views_density.dart';

import '../../redux/app_state.dart';

// The settings a client of Studio's MCP server may read and set
// (ADR 0079), as they are written on the wire: names of enums, numbers of
// logical pixels, yes and no. A closed list: a setting Studio gains is not
// offered until it is added here.

/// The narrowest and the widest a panel may be asked to be; the panel
/// keeps its own bounds when it draws.
const double minPanelWidth = 120;
const double maxPanelWidth = 1200;

/// The panel or project a setting is of: what `of` may be. Null: the
/// setting is of nothing.
Iterable<String>? settingsOf(
  StudioSetting setting,
  Iterable<String> projects,
) => switch (setting) {
  .theme || .language || .density => null,
  .panelWidth => [for (final s in PanelSlot.values) s.name],
  .previewInFront => projects,
};

/// The value of [setting] now. [inFront]: the projects whose preview
/// window is kept in front.
JsonValue settingNow(
  AppState state,
  StudioSetting setting, {
  required Set<String> inFront,
  String? of,
}) => JsonValue.of(switch (setting) {
  .theme => state.theme.mode.name,
  .language => state.language.locale,
  .density => state.views.density.name,
  .panelWidth => switch (_panel(of)) {
    final slot? => state.panels.widths[slot],
    null => null,
  },
  .previewInFront => inFront.contains(of),
});

/// The values [setting] takes, when they are names.
List<String>? settingChoices(StudioSetting setting, List<String> languages) =>
    switch (setting) {
      .theme => [for (final m in ThemeMode.values) m.name],
      .language => languages,
      .density => [for (final d in ViewsDensity.values) d.name],
      .panelWidth || .previewInFront => null,
    };

/// Whether [value] is one [setting] takes.
bool settingTakes(
  StudioSetting setting,
  JsonValue value,
  List<String> languages,
) => switch ((setting, value)) {
  (.theme || .language || .density, JsonText(:final text)) =>
    settingChoices(setting, languages)?.contains(text) ?? false,
  // null: the panel's own width
  (.panelWidth, JsonNull()) => true,
  (.panelWidth, JsonNumber(:final value)) =>
    value >= minPanelWidth && value <= maxPanelWidth,
  (.previewInFront, JsonBool()) => true,
  _ => false,
};

/// [state] with [setting] at [value] (one [settingTakes]); the same state
/// for a setting that is not in it (a window's).
AppState settingPut(
  AppState state,
  StudioSetting setting,
  JsonValue value, {
  String? of,
}) {
  final text = switch (value) {
    JsonText(:final text) => text,
    _ => null,
  };
  switch (setting) {
    case .theme:
      final mode = ThemeMode.values.asNameMap()[text];
      return mode == null ? state : state.copyWith.theme(mode: mode);
    case .language:
      return text == null ? state : state.copyWith.language(locale: text);
    case .density:
      final density = ViewsDensity.values.asNameMap()[text];
      return density == null ? state : state.copyWith.views(density: density);
    case .panelWidth:
      final slot = _panel(of);
      final widths = state.panels.widths;
      return slot == null
          ? state
          : state.copyWith.panels(
              widths: switch (value) {
                JsonNumber(:final value) => widths.add(slot, value.toDouble()),
                _ => widths.remove(slot),
              },
            );
    case .previewInFront:
      return state;
  }
}

PanelSlot? _panel(String? of) => PanelSlot.values.asNameMap()[of];
