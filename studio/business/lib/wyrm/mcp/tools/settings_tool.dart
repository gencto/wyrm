import 'package:models/mcp_tool_id.dart';
import 'package:models/studio_setting.dart';

import '../../decode/studio_settings.dart';
import '../studio_host.dart';
import '../studio_tool.dart';

/// `studio_settings`: the settings a client may set, and a few it may
/// only read.
final class SettingsTool extends StudioTool {
  const SettingsTool();

  @override
  McpToolId get id => .settings;

  @override
  String get title => 'Studio: its settings';

  @override
  String get description =>
      'The settings studio_settings_set can change, each with its value now '
      'and, when they are names, its `choices`. `of` names the panel or the '
      'project a setting is of. `read_only` holds what only the person sets.';

  @override
  Map<String, Object?> input(StudioContract contract) => const {
    'type': 'object',
    'additionalProperties': false,
    'properties': <String, Object?>{},
  };

  @override
  Future<ToolAnswer> run(ToolCall call) async {
    final projects = await call.deps.viewProjects.list();
    final inFront = await call.deps.viewProjects.focused();
    final share = call.views.share;
    return ToolJson({
      'settings': [
        for (final s in StudioSetting.values)
          for (final String? of
              in settingsOf(s, projects.map((p) => p.id)) ??
                  const <String?>[null])
            {
              'name': s.wire,
              'of': ?of,
              'value': settingNow(
                call.state,
                s,
                of: of,
                inFront: inFront,
              ).raw,
              'choices': ?settingChoices(s, call.host.languages),
              'note': ?_note(s),
            },
      ],
      'read_only': {
        'gateway': call.deps.session?.base.origin,
        'share_views': {'on': share.on, 'port': share.port},
        'tray': call.host.inTray,
      },
    });
  }

  static String? _note(StudioSetting s) => switch (s) {
    .density =>
      'Only the views lab draws at it. A running project takes its density '
          'from the width of its window.',
    .panelWidth => 'Logical pixels; null is the width Studio gives it.',
    .previewInFront => 'Over the other windows.',
    .theme || .language => null,
  };
}
