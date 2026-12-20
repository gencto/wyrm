import 'package:models/broker_self_update.dart';
import 'package:models/self_update_state.dart';
import 'package:ui/models/disabled.dart';
import 'package:ui/overlays/broker_update_sheet.dart';

// What the broker says of its own update (`models`, ADR 0048 §2.4) as the
// broker update dialog draws it (`ui`): the stage is decided here, once,
// by exhaustive switches (studio-rules §3).

/// The screen of the broker update dialog: the review until the dialog
/// follows an update, a result only once the gateway is back.
BrokerUpdateStage brokerUpdateStageOf({
  required SelfUpdateMode mode,
  required SelfUpdateState state,
  required bool follow,
  required bool connected,
}) {
  if (mode == SelfUpdateMode.external) {
    return .external;
  }
  if (!follow) {
    return .review;
  }
  return switch (state) {
    SelfUpdateState.confirmed when connected => .confirmed,
    SelfUpdateState.rolledBack when connected => .rolledBack,
    SelfUpdateState.none ||
    SelfUpdateState.staged ||
    SelfUpdateState.trial ||
    SelfUpdateState.confirmed ||
    SelfUpdateState.rolledBack => .restarting,
  };
}

extension UpdateLastFacts on UpdateLast {
  BrokerUpdateFacts get facts => BrokerUpdateFacts(
    from: from,
    to: to,
    reason: reason,
    downS: downS,
    linksBack: linksBack,
    links: links,
    backS: backS,
    rollbackUntil: rollbackUntil,
  );
}

/// What the broker update dialog draws, from what the broker says of its
/// update and the dialog's own state.
BrokerUpdateData brokerUpdateDataOf({
  required String site,
  required String version,
  required String latest,
  bool follow = false,
  SelfUpdateMode mode = SelfUpdateMode.self,
  SelfUpdateState updateState = SelfUpdateState.none,
  UpdateLast last = const UpdateLast(),
  bool connected = true,
  int lostSeconds = 0,
  String confirm = '',
  bool busy = false,
  Disabled? reason,
}) => BrokerUpdateData(
  site: site,
  version: version,
  latest: latest,
  stage: brokerUpdateStageOf(
    mode: mode,
    state: updateState,
    follow: follow,
    connected: connected,
  ),
  last: last.facts,
  connected: connected,
  trial: updateState == SelfUpdateState.trial,
  lostSeconds: lostSeconds,
  confirm: confirm,
  busy: busy,
  reason: reason,
);
