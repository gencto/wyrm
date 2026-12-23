import 'package:freezed_annotation/freezed_annotation.dart' hide JsonValue;

import 'json_value.dart';
import 'studio_setting.dart';

part 'setting_change.freezed.dart';

/// A setting a client of Studio's MCP server set (ADR 0079): what the
/// notice names and what its *Undo* puts back.
@freezed
abstract class SettingChange with _$SettingChange {
  const factory SettingChange({
    /// The client's name.
    required String client,
    required StudioSetting setting,

    /// The value before, as the setting is written.
    required JsonValue before,

    /// The panel or the project, for a setting of one.
    String? of,
  }) = _SettingChange;
}
