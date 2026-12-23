import 'package:business/redux/app_state.dart';
import 'package:models/view_share.dart';
import 'package:models/viewer_record_problem.dart';
import 'package:ui/overlays/viewer_server_dialog.dart';
import 'package:ui/pages/views_page.dart';

/// What *Viewer server…* draws (ADR 0078).
ViewerServerDialogVm viewerServerVmOf(Selectors r) {
  final share = r.views.share;
  return ViewerServerDialogVm(
    site: r.site.name ?? '',
    port: share.portSetting,
    proposed: share.proposed.unlockView,
    admin: r.site.isAdmin,
    network: share.network,
    busy: r.waiting.viewerServer,
    record: switch (share.record) {
      null => null,
      final v => ViewerServerRecordVm(
        name: v.name,
        names: v.names.unlockView,
        port: v.port,
        until: DateTime.fromMillisecondsSinceEpoch(v.notAfter * 1000),
        caFingerprint: v.caFingerprint,
        enabled: v.enabled,
        fault: v.problem?.fault,
        refusedName: v.refusedName,
      ),
    },
  );
}

extension on ViewerRecordProblem {
  ViewerServerFault get fault => switch (this) {
    ViewerRecordProblem.refused => .refused,
    ViewerRecordProblem.nameRefused => .nameRefused,
    ViewerRecordProblem.expired => .expired,
    ViewerRecordProblem.address => .address,
    ViewerRecordProblem.port => .port,
  };
}

/// The row *Viewer server…* of Views; null while the gateway registers
/// none and this Studio has no record there.
ViewsServerState? viewsServerOf(ViewShare share) => switch (share.record) {
  null => share.offered ? .unregistered : null,
  final r when !r.enabled => .disabled,
  final r when r.problem != null => .trouble,
  _ => .registered,
};
