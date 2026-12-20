import 'package:flutter/foundation.dart';
import 'package:localization/localization.dart';

import '../containers/fact_grid.dart';
import '../models/disabled.dart';
import 'task_sheet.dart';

/// Which screen of a broker update the dialog shows.
enum BrokerUpdateStage { review, restarting, confirmed, rolledBack, external }

/// The facts of the broker's last update (`sys/update_last`, ADR 0048
/// §2.4), as the broker wrote them.
final class BrokerUpdateFacts {
  const BrokerUpdateFacts({
    this.from,
    this.to,
    this.reason,
    this.downS,
    this.linksBack,
    this.links,
    this.backS,
    this.rollbackUntil,
  });

  /// The version updated from and to.
  final String? from;
  final String? to;

  /// Why it rolled back.
  final String? reason;

  /// Seconds the broker was down.
  final String? downS;

  /// Links back after the restart, of [links], in [backS] seconds.
  final String? linksBack;
  final String? links;
  final String? backS;

  /// Until when a roll back is offered.
  final String? rollbackUntil;
}

/// What the broker update dialog is built from (boards `BrokerUpdate*`,
/// spec `docs/design/specs/updates-backups.md` §3), as typed values: the
/// stage is decided where the broker's own words are mapped (`app`), the
/// sheet words it here (studio-rules §3, §5).
final class BrokerUpdateData {
  const BrokerUpdateData({
    required this.site,
    required this.version,
    required this.latest,
    this.stage = BrokerUpdateStage.review,
    this.last = const BrokerUpdateFacts(),
    this.connected = true,
    this.trial = false,
    this.lostSeconds = 0,
    this.confirm = '',
    this.busy = false,
    this.reason,
  });

  final String site;

  /// `sys/version`: what runs now.
  final String version;

  /// `sys/latest`: the release the channel offers.
  final String latest;

  /// The screen the dialog shows.
  final BrokerUpdateStage stage;

  /// `sys/update_last`: the last update's facts.
  final BrokerUpdateFacts last;

  /// The gateway socket is up.
  final bool connected;

  /// `sys/update_state` says the new version runs on trial.
  final bool trial;

  /// How long the gateway has been lost.
  final int lostSeconds;

  /// What the user typed to confirm.
  final String confirm;
  final bool busy;
  final Disabled? reason;

  String get from => last.from ?? version;
  String get to => last.to ?? latest;
}

/// The broker update dialog at its stage.
TaskSheetVm brokerUpdateSheet(
  BrokerUpdateData d, {
  ValueChanged<String>? onConfirm,
}) => switch (d.stage) {
  .review => _review(d, onConfirm),
  .restarting => _restarting(d),
  .confirmed => _confirmed(d),
  .rolledBack => _rolledBack(d),
  .external => _external(d),
};

TaskSheetVm _review(BrokerUpdateData d, ValueChanged<String>? onConfirm) {
  final l = S.current;
  final typed = d.confirm == d.site;
  return TaskSheetVm(
    title: l.bupTitle(d.site, d.latest),
    pill: '${d.version} → ${d.latest}',
    pillTone: .ember,
    sub: l.bupSub,
    blocks: [
      SheetLabel(l.bupChecked),
      // The broker checks these when the update starts and refuses it with
      // the one that failed; nothing changes before they pass.
      SheetCard(title: l.bupCheckSigned, detail: l.bupCheckSignedNote),
      SheetCard(title: l.bupCheckConfig, detail: l.bupCheckConfigNote),
      SheetCard(title: l.bupCheckRoom, detail: l.bupCheckRoomNote),
      SheetCard(
        tone: .warn,
        title: l.bupCheckSchema,
        detail: l.bupCheckSchemaNote(d.version),
      ),
      SheetCard(
        tone: .warn,
        title: l.bupCheckStandby,
        detail: l.bupCheckStandbyNote,
      ),
      SheetLabel(l.bupHow),
      SheetBullets(
        [
          l.bupStep1,
          l.bupStep2(d.version),
          l.bupStep3(d.latest),
          l.bupStep4(d.latest),
          l.bupStep5(d.version),
        ],
        numbered: true,
      ),
      SheetField(
        slot: SheetSlot.brokerUpdateConfirm,
        label: l.bupType(d.site),
        value: d.confirm,
        hint: d.site,
        onChanged: onConfirm,
      ),
    ],
    note: d.reason?.text ?? l.bupNeedsConfig,
    secondary: l.cancel,
    primary: l.bupDo,
    primaryEnabled: d.reason == null && typed,
    primaryReason: d.reason?.text ?? (typed ? null : l.bupType(d.site)),
    busy: d.busy,
  );
}

String _clock(int seconds) {
  String two(int n) => n.toString().padLeft(2, '0');
  return '${two(seconds ~/ 60)}:${two(seconds % 60)}';
}

TaskSheetVm _restarting(BrokerUpdateData d) {
  final l = S.current;
  // Before the restart the steps are the action's; after it, what
  // `update_state` says once the socket is back.
  final back = d.connected && d.trial;
  SheetStepState after(bool done, bool now) =>
      done ? .done : (now ? .now : .todo);
  return TaskSheetVm(
    title: l.bupUpdating(d.site),
    pill: l.bupPillRestarting,
    pillTone: .ember,
    sub: l.bupUpdatingSub,
    blocks: [
      SheetSpinner(
        title: l.bupRestarting(d.site, d.to),
        text: d.connected ? l.bupOnTrial : l.bupLost(_clock(d.lostSeconds)),
      ),
      SheetSteps([
        SheetStep(l.bupDonePreBackup, .done),
        SheetStep(l.bupDoneStaged(d.to), .done),
        SheetStep(
          l.bupDoneRestart(d.from, d.to),
          after(back, !d.connected),
        ),
        SheetStep(l.bupDoneBack, after(false, back)),
        SheetStep(l.bupDoneConfirmed, .todo),
      ]),
      SheetText(l.bupMeanwhile, small: true),
    ],
    note: l.bupClosing,
    secondary: l.bupHide,
    primary: l.bupReconnecting,
    primaryEnabled: false,
    busy: true,
  );
}

TaskSheetVm _confirmed(BrokerUpdateData d) {
  final l = S.current;
  String fact(String? v) => v ?? '—';
  return TaskSheetVm(
    title: l.bupUpdated(d.site),
    pill: d.to,
    pillTone: .good,
    blocks: [
      SheetBanner(
        title: l.bupRuns(d.site, d.to),
        text: l.bupRunsNote(d.from),
      ),
      SheetFacts([
        FactVm(label: l.bupFactVersion, value: '${d.from} → ${d.to}'),
        FactVm(
          label: l.bupFactDown,
          value: l.bupSeconds(fact(d.last.downS)),
        ),
        FactVm(
          label: l.bupFactLinks,
          value: l.bupLinksBack(
            fact(d.last.linksBack),
            fact(d.last.links),
            fact(d.last.backS),
          ),
        ),
        FactVm(
          label: l.bupFactRollBack,
          value: l.bupRollBackUntil(fact(d.last.rollbackUntil)),
        ),
        FactVm(label: l.bupFactAudit, value: 'update_start, update_confirmed'),
      ]),
    ],
    note: d.reason?.text,
    secondary: l.updClose,
    primary: l.updRollBackTo(d.from),
    primaryQuiet: true,
    primaryEnabled: d.reason == null,
    primaryReason: d.reason?.text,
    busy: d.busy,
  );
}

TaskSheetVm _rolledBack(BrokerUpdateData d) {
  final l = S.current;
  return TaskSheetVm(
    title: l.bupRolledBack,
    pill: d.from,
    pillTone: .warn,
    blocks: [
      SheetBanner(
        tone: .warn,
        title: l.bupBackOn(d.from),
        text: l.bupBackOnNote(d.to, d.from),
      ),
      SheetFacts([
        FactVm(label: l.bupFactTried, value: d.to),
        FactVm(label: l.bupFactReason, value: d.last.reason ?? '—'),
        FactVm(label: l.bupFactNow, value: d.from),
        FactVm(label: l.bupFactAudit, value: 'update_rollback'),
      ]),
    ],
    secondary: l.updClose,
    primary: l.bupOpenLog(d.to),
  );
}

TaskSheetVm _external(BrokerUpdateData d) {
  final l = S.current;
  return TaskSheetVm(
    title: l.bupTitle(d.site, d.latest),
    pill: l.bupPillContainer,
    blocks: [
      SheetText(l.bupExternal),
      SheetCode(
        'image: ghcr.io/gencto/wyrmd:${d.latest}\n'
        'docker compose pull wyrmd && docker compose up -d wyrmd',
      ),
      SheetText(l.bupExternalBackup),
    ],
    secondary: l.updClose,
    primary: l.bupMakeBackup,
    primaryEnabled: d.reason == null,
    primaryReason: d.reason?.text,
  );
}
