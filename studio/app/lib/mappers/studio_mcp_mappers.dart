import 'package:business/redux/app_state.dart';
import 'package:business/redux/services/studio_mcp/studio_mcp.dart';
import 'package:business/wyrm/mcp/studio_mcp.dart';
import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/mcp_call.dart';
import 'package:models/mcp_refusal.dart';
import 'package:models/studio_setting.dart';
import 'package:ui/alerts/toast_stack.dart';
import 'package:ui/system/studio_mcp_dialog.dart';

/// What *Studio for Claude* draws (ADR 0079).
StudioMcpVm studioMcpVmOf(Selectors r) {
  final s = r.studioMcp;
  return StudioMcpVm(
    address: StudioMcp.addressOf(s.port ?? StudioMcp.usualPort),
    port: StudioMcp.usualPort,
    now: r.clock.now,
    most: StudioMcpService.maxClients,
    on: s.enabled,
    moved: s.moved,
    fault: s.fault,
    busy: r.waiting.addMcpClient,
    clients: [
      for (final c in s.clients)
        McpClientVm(
          id: c.id,
          name: c.name,
          lastUsed: c.lastUsed,
          maySee: c.maySee,
          calls: [
            for (final call in s.calls[c.id] ?? const IListConst(<McpCall>[]))
              call.vm,
          ],
        ),
    ],
  );
}

extension on McpCall {
  McpCallVm get vm => McpCallVm(
    tool: tool.wire,
    at: at,
    project: project ?? '',
    answer: switch (refusal) {
      null => .answered,
      McpRefusal.locked => .locked,
      McpRefusal.loggedOut => .loggedOut,
      McpRefusal.notAllowed => .notAllowed,
      McpRefusal.notFound => .notFound,
      McpRefusal.tooBig => .tooBig,
      McpRefusal.stale => .stale,
      McpRefusal.invalid => .invalid,
      McpRefusal.busy => .busy,
      McpRefusal.failed => .failed,
    },
  );
}

extension StudioSettingDrawn on StudioSetting {
  SettingSaid get ui => switch (this) {
    StudioSetting.theme => .theme,
    StudioSetting.language => .language,
    StudioSetting.density => .density,
    StudioSetting.panelWidth => .panel,
    StudioSetting.previewInFront => .preview,
  };
}
