import 'package:business/redux/backups/models/backups_state.dart';
import 'package:business/redux/last_result.dart';
import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/attention_item.dart';
import 'package:models/backup_job.dart';
import 'package:models/backup_kind.dart';
import 'package:models/backup_status.dart';
import 'package:models/backups_read.dart';
import 'package:models/broker_self_update.dart';
import 'package:models/file_write_fault.dart';
import 'package:models/link_info.dart';
import 'package:models/log_level.dart';
import 'package:models/log_line.dart';
import 'package:models/log_read_error.dart';
import 'package:models/self_update_state.dart';
import 'package:models/standby_state.dart';
import 'package:models/sys_status.dart';
import 'package:models/sys_value.dart';
import 'package:models/system_notice.dart';
import 'package:models/system_tab.dart';
import 'package:models/traffic_measure.dart';
import 'package:models/traffic_sample.dart';
import 'package:models/trend_span_view.dart';
import 'package:ui/alerts/system_toast.dart';
import 'package:ui/pages/system_data.dart';

import '../navigation/system_place.dart';
import 'backup_mappers.dart';

// System's domain as `ui` draws it (studio-rules §3): one exhaustive
// switch per enum, both ways where a control reports a `ui` value back. A
// new value on either side is a compile error here, not a silent default.

extension SystemTabSys on SystemTab {
  SysTab get sys => switch (this) {
    SystemTab.overview => SysTab.overview,
    SystemTab.availability => SysTab.availability,
    SystemTab.log => SysTab.log,
    SystemTab.maintenance => SysTab.maintenance,
  };
}

extension SysTabDomain on SysTab {
  SystemTab get domain => switch (this) {
    SysTab.overview => SystemTab.overview,
    SysTab.availability => SystemTab.availability,
    SysTab.log => SystemTab.log,
    SysTab.maintenance => SystemTab.maintenance,
  };
}

extension TrafficMeasureSys on TrafficMeasure {
  SysMeasure get sys => switch (this) {
    TrafficMeasure.messages => SysMeasure.messages,
    TrafficMeasure.frames => SysMeasure.frames,
    TrafficMeasure.bytes => SysMeasure.bytes,
  };
}

extension SysMeasureDomain on SysMeasure {
  TrafficMeasure get domain => switch (this) {
    SysMeasure.messages => TrafficMeasure.messages,
    SysMeasure.frames => TrafficMeasure.frames,
    SysMeasure.bytes => TrafficMeasure.bytes,
  };
}

extension LogLevelSys on LogLevel {
  SysLevel get sys => switch (this) {
    LogLevel.error => SysLevel.error,
    LogLevel.warn => SysLevel.warn,
    LogLevel.info => SysLevel.info,
    LogLevel.debug => SysLevel.debug,
    LogLevel.trace => SysLevel.trace,
  };
}

extension SysLevelDomain on SysLevel {
  LogLevel get domain => switch (this) {
    SysLevel.error => LogLevel.error,
    SysLevel.warn => LogLevel.warn,
    SysLevel.info => LogLevel.info,
    SysLevel.debug => LogLevel.debug,
    SysLevel.trace => LogLevel.trace,
  };
}

extension StandbyStateSys on StandbyState {
  /// Null before `standby_connected` arrived.
  SysStandby? get sys => switch (this) {
    StandbyState.unknown => null,
    StandbyState.none => SysStandby.none,
    StandbyState.following => SysStandby.following,
    StandbyState.behind => SysStandby.behind,
  };
}

extension SysTileKeyValue on SysTileKey {
  /// The value of `sys` the tile shows.
  SysValue get value => switch (this) {
    SysTileKey.linksConnected => SysValue.linksConnected,
    SysTileKey.quarantined => SysValue.quarantined,
    SysTileKey.packagesTotal => SysValue.packagesTotal,
    SysTileKey.upstreamConnected => SysValue.upstreamConnected,
    SysTileKey.downstreamConnected => SysValue.downstreamConnected,
    SysTileKey.sessions => SysValue.sessions,
    SysTileKey.cpu => SysValue.cpu,
    SysTileKey.memory => SysValue.memory,
    SysTileKey.diskFree => SysValue.diskFree,
    SysTileKey.dataSize => SysValue.dataSize,
    SysTileKey.aclDenied => SysValue.aclDenied,
    SysTileKey.auditRecords => SysValue.auditRecords,
    SysTileKey.standbyConnected => SysValue.standbyConnected,
    SysTileKey.standbyLag => SysValue.standbyLag,
    SysTileKey.arbiterLease => SysValue.arbiterLease,
    SysTileKey.standbyForks => SysValue.standbyForks,
  };

  /// Where the tile leads; null for a tile that is not a link.
  SystemPlace? get place => switch (this) {
    SysTileKey.linksConnected || SysTileKey.packagesTotal => SystemPlace.links,
    SysTileKey.quarantined => SystemPlace.quarantine,
    SysTileKey.upstreamConnected ||
    SysTileKey.downstreamConnected => SystemPlace.sites,
    SysTileKey.dataSize => SystemPlace.history,
    SysTileKey.aclDenied || SysTileKey.auditRecords => SystemPlace.audit,
    SysTileKey.sessions ||
    SysTileKey.cpu ||
    SysTileKey.memory ||
    SysTileKey.diskFree ||
    SysTileKey.standbyConnected ||
    SysTileKey.standbyLag ||
    SysTileKey.arbiterLease ||
    SysTileKey.standbyForks => null,
  };
}

extension SysElsewherePlace on SysElsewhere {
  SystemPlace get place => switch (this) {
    SysElsewhere.quarantine => SystemPlace.quarantine,
    SysElsewhere.sites => SystemPlace.sites,
    SysElsewhere.access => SystemPlace.access,
    SysElsewhere.history => SystemPlace.history,
    SysElsewhere.gallery => SystemPlace.gallery,
    SysElsewhere.viewsLab => SystemPlace.viewsLab,
  };
}

extension AttentionItemSys on AttentionItem {
  SysAttentionData get sys => switch (this) {
    AttentionStandbyBehind(:final lag, :final forks) => SysStandbyBehind(
      lag: lag,
      forks: forks,
    ),
    AttentionLinkFailed(:final link) => SysLinkFailed(link),
    AttentionQuarantine(:final node, :final cn, :final since) =>
      SysQuarantineWaiting(node: node, cn: cn, since: since),
    AttentionBrokerWaiting(:final node, :final cn, :final relays) =>
      SysBrokerWaiting(node: node, cn: cn, relays: relays),
    AttentionWaitingNotRead(:final node, :final cn) => SysWaitingNotRead(
      node: node,
      cn: cn,
    ),
    AttentionAclGrown(:final grown, :final seen) => SysAclGrown(
      grown: grown,
      seen: seen,
    ),
    AttentionAccessRequests(:final count) => SysAccessRequests(count),
    AttentionNoStandby() => const SysNoStandby(),
  };
}

extension LogLineSys on LogLine {
  SysLogLine get sys => SysLogLine(
    time: time,
    at: at,
    level: level?.sys,
    target: target,
    message: message,
  );
}

extension TrafficSampleSys on TrafficSample {
  /// The rates of [measure] at this sample, unscaled.
  SysRate rateOf(TrafficMeasure measure) => SysRate(
    time.microsecondsSinceEpoch,
    rate(measure, inward: true),
    rate(measure, inward: false),
  );
}

/// The ring of [samples] as rates of [measure]: mapped again only when the
/// ring or the measure is another (up to one hour of samples, not on every
/// dispatch).
List<SysRate> sysRatesOf(
  IList<TrafficSample> samples,
  TrafficMeasure measure,
) => _rates.of(
  [samples, measure],
  () => [for (final s in samples) s.rateOf(measure)],
);

final _rates = LastResult<List<SysRate>>();

extension TrafficMeasureData on TrafficMeasure {
  /// System's traffic trend of this measure: the decoded `sys` [status]
  /// gives the rates now, [samples] the ring, [window] the window on it;
  /// [unit] is the rates' unit.
  SysTrafficData traffic(
    SysStatus status, {
    required String? unit,
    required IList<TrafficSample> samples,
    required TrendSpanView? window,
  }) => SysTrafficData(
    measure: sys,
    inKey: inward.key,
    outKey: outward.key,
    inNow: status[inward],
    outNow: status[outward],
    unit: unit,
    samples: sysRatesOf(samples, this),
    window: window?.sys,
  );
}

extension BackupSendStatusSys on BackupSendStatus {
  /// The backup is being sent to a file store now.
  bool get sending => switch (this) {
    BackupSendStatus.sending => true,
    BackupSendStatus.none ||
    BackupSendStatus.done ||
    BackupSendStatus.failed => false,
  };
}

extension BackupsReadCard on BackupsRead {
  /// The card *Backups* of System: none for a broker without
  /// `sys/backups` (or before the first read), a card that says it was
  /// not read or that the read failed, or the kept backups ([rows]) with
  /// those that could not be read ([unread]).
  SysBackupsData? card({
    required int keepDays,
    required List<BackupJob> rows,
    required IList<String> unread,
  }) => switch (this) {
    BackupsRead.absent || BackupsRead.unknown => null,
    BackupsRead.unreadable => const SysBackupsUnreadable(),
    BackupsRead.failed => const SysBackupsFailed(),
    BackupsRead.read => SysBackupsRead(
      keepDays: keepDays,
      rows: [for (final j in rows) j.row],
      unread: unread.unlock,
    ),
  };
}

extension BackupsCard on BackupsState {
  /// The card *Backups* of System from what is known of `sys/backups`,
  /// with the kept backups [rows].
  SysBackupsData? card(List<BackupJob> rows) =>
      availability.card(keepDays: keepDays, rows: rows, unread: unread);
}

extension StaleLink on LinkInfo {
  /// The link as *Clear connections* lists it.
  SysStaleLink get stale => SysStaleLink(id, cn: certificateCn);
}

extension BackupJobRow on BackupJob {
  SysBackupRow get row => SysBackupRow(
    id: id,
    name: name,
    kind: switch (kind) {
      BackupKind.full => const SysBackupFull(),
      BackupKind.link => SysBackupOfLink(link),
      BackupKind.preUpdate => const SysBackupPreUpdate(),
      BackupKind.preRestore => const SysBackupPreRestore(),
    },
    // the row says one thing, in this order: being made, failed, being
    // sent, else its size
    step: switch (status) {
      BackupStatus.running => SysBackupRunning(progress),
      BackupStatus.failed => const SysBackupMakeFailed(),
      BackupStatus.unknown || BackupStatus.done =>
        sendStatus.sending
            ? SysBackupSending(sendProgress)
            : const SysBackupKept(),
    },
    sections: [for (final s in sections) s.part],
    created: created,
    size: size,
  );
}

extension SelfUpdateStateSys on SelfUpdateState {
  SysSelfUpdate get sys => switch (this) {
    SelfUpdateState.staged || SelfUpdateState.trial => SysSelfUpdate.trial,
    SelfUpdateState.rolledBack => SysSelfUpdate.rolledBack,
    SelfUpdateState.none || SelfUpdateState.confirmed => SysSelfUpdate.idle,
  };
}

extension BrokerSelfUpdateCard on BrokerSelfUpdate {
  SysVersionData get card => SysVersionData(
    version: version,
    latest: latest,
    state: state.sys,
    newer: newer,
    runs: state.runs,
  );
}

extension SystemNoticeToast on SystemNotice {
  SysToastVm get toast => switch (this) {
    ProfilePutNotice(:final name) => SysToastVm(
      SysToast.profilePut,
      subject: name,
    ),
    ProfileRemovedNotice(:final name) => SysToastVm(
      SysToast.profileRemoved,
      subject: name,
    ),
    CommandCopiedNotice() => const SysToastVm(SysToast.commandCopied),
    GuideCopiedNotice(:final url) => SysToastVm(
      SysToast.guideCopied,
      subject: url,
    ),
    LogCopiedNotice(:final lines) => SysToastVm(
      SysToast.logCopied,
      count: lines,
    ),
    LogSavedNotice(:final path) => SysToastVm(
      SysToast.logSaved,
      subject: path,
    ),
    LogNotSavedNotice(:final fault) => SysToastVm(
      SysToast.logNotSaved,
      fault: fault.ui,
    ),
    CaSavedNotice(:final path) => SysToastVm(SysToast.caSaved, subject: path),
    CaNotSavedNotice(:final fault) => SysToastVm(
      SysToast.caNotSaved,
      fault: fault.ui,
    ),
    ClearedNotice(:final ids) when ids.isEmpty => const SysToastVm(
      SysToast.clearedNone,
    ),
    ClearedNotice(:final ids) => SysToastVm(
      SysToast.cleared,
      items: ids.toList(),
    ),
  };
}

extension SysStatusBroker on SysStatus {
  /// Every tile's reading: its key, its value, the node's [unit] and
  /// description ([about]).
  IMap<SysTileKey, SysReading> readings({
    required String? Function(SysValue v) unit,
    required String Function(SysValue v) about,
  }) => {
    for (final t in SysTileKey.values)
      t: SysReading(
        key: t.value.key,
        value: this[t.value],
        unit: unit(t.value),
        about: about(t.value),
      ),
  }.lock;

  /// The broker's build and when it started.
  SysBroker get broker => SysBroker(
    version: version,
    zenohVersion: zenohVersion,
    distribution: distribution,
    started: startTime,
    uptime: uptime,
  );
}

extension TrendSpanSys on TrendSpanView {
  SysTrendWindow get sys => SysTrendWindow(
    rangeStart: rangeStart,
    rangeEnd: rangeEnd,
    windowStart: windowStart,
    windowEnd: windowEnd,
    minWindow: minWindow,
    following: following,
  );
}

extension LogReadErrorSys on LogReadError {
  SysLogError get sys => switch (this) {
    LogRefused(:final status, :final message) => SysLogRefused(
      status,
      message,
    ),
    LogInvalid(:final field, :final reason) => SysLogInvalid(field, reason),
  };
}

extension FileWriteFaultUi on FileWriteFault {
  SysWriteFault get ui => switch (this) {
    FileWriteFault.noRoom => SysWriteFault.noRoom,
    FileWriteFault.noAccess => SysWriteFault.noAccess,
    FileWriteFault.failed => SysWriteFault.failed,
  };
}
