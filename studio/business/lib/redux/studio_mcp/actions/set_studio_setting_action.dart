import 'package:models/json_value.dart';
import 'package:models/setting_change.dart';
import 'package:models/studio_notice.dart';
import 'package:models/studio_setting.dart';

import '../../../wyrm/decode/studio_settings.dart';
import '../../../wyrm/failures.dart';
import '../../app_state.dart';
import '../../common/action.dart';

/// Puts [setting] (of the panel or project [of]) at [value]. Set by a
/// [client] of Studio's MCP server, the person gets a notice with *Undo*.
class SetStudioSettingAction extends Action {
  SetStudioSettingAction(
    this.setting,
    this.value, {
    this.of,
    this.client,
    this.still,
  });

  final StudioSetting setting;
  final JsonValue value;
  final String? of;

  /// The name of the client; null: the person undid it.
  final String? client;

  /// Asked right before the setting changes; null: it may.
  final bool Function()? still;

  @override
  Future<AppState?> reduce() async {
    final before = settingNow(
      state,
      setting,
      of: of,
      inFront: await deps.viewProjects.focused(),
    );
    if (before == value || !(still?.call() ?? true)) {
      return null;
    }
    if (setting == StudioSetting.previewInFront) {
      await deps.studioMcp.host?.keepInFront(
        of ?? '',
        on: value == const JsonBool(true),
      );
    }
    final next = settingPut(state, setting, value, of: of);
    final by = client;
    return by == null
        ? next
        : next.copyWith.problems(
            notices: next.problems.notices.add(
              StudioNotice(
                id: nextErrorId(),
                setting: SettingChange(
                  client: by,
                  setting: setting,
                  before: before,
                  of: of,
                ),
              ),
            ),
          );
  }
}
