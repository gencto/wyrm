import 'package:models/json_value.dart';
import 'package:models/mcp_refusal.dart';
import 'package:models/mcp_tool_id.dart';
import 'package:models/studio_setting.dart';

import '../../../redux/studio_mcp/actions/set_studio_setting_action.dart';
import '../../decode/studio_settings.dart';
import '../studio_host.dart';
import '../studio_tool.dart';
import 'open_tool.dart' show keepsInbox;

/// `studio_settings_set`: sets one of the settings; the person sees a
/// notice with *Undo*.
final class SettingsSetTool extends StudioTool {
  SettingsSetTool();

  /// The most changes of one client in a minute: each is seen at once.
  static const maxAMinute = 10;

  /// When each client (its id) changed one lately.
  final _times = <String, List<DateTime>>{};

  @override
  McpToolId get id => .settingsSet;

  @override
  String get title => 'Studio: change a setting';

  @override
  String get description =>
      'Sets one setting of studio_settings. The person sees at once what '
      'changed and can undo it.';

  @override
  bool get readOnly => false;

  @override
  Map<String, Object?> input(StudioContract contract) => {
    'type': 'object',
    'additionalProperties': false,
    'properties': {
      'name': {
        'type': 'string',
        'enum': [for (final s in StudioSetting.values) s.wire],
      },
      'of': {
        'type': 'string',
        'maxLength': 64,
        'description': 'The panel or the project, for a setting of one.',
      },
      'value': {
        'type': ['string', 'number', 'boolean', 'null'],
      },
    },
    'required': ['name', 'value'],
  };

  @override
  Future<ToolAnswer> run(ToolCall call) async {
    final args = call.args;
    final setting = args.choice('name', StudioSetting.values, (s) => s.wire);
    final value = args.value('value');
    if (setting == null || value == null) {
      throw const ToolRefused(
        McpRefusal.invalid,
        'Give `name` and `value`.',
      );
    }
    final of = args.textOr('of', max: 64);
    final projects = await call.deps.viewProjects.list();
    final all = settingsOf(setting, projects.map((p) => p.id));
    if (all == null ? of != null : !all.contains(of)) {
      throw const ToolRefused(
        McpRefusal.invalid,
        '`of` is not one studio_settings lists for this setting.',
      );
    }
    if (!settingTakes(setting, value, call.host.languages)) {
      throw const ToolRefused(
        McpRefusal.invalid,
        '`value` is not one this setting takes.',
      );
    }
    keepsInbox(call);
    final now = call.deps.clock();
    _times.removeWhere(
      (id, _) => !call.studioMcp.clients.any((c) => c.id == id),
    );
    final times = (_times[call.client.id] ??= [])
      ..removeWhere((t) => now.difference(t) >= const Duration(minutes: 1));
    if (times.length >= maxAMinute) {
      throw const ToolRefused(
        McpRefusal.busy,
        'At most $maxAMinute settings a minute: the person sees each change.',
      );
    }
    times.add(now);
    await call.dispatch(
      SetStudioSettingAction(
        setting,
        value,
        of: of,
        client: call.client.name,
        still: call.mayAct,
      ),
    );
    return ToolJson({
      'name': setting.wire,
      'of': ?of,
      'value': value is JsonNull ? null : value.raw,
    });
  }
}
