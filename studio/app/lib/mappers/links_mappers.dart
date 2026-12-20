import 'package:async_redux/async_redux.dart';
import 'package:business/redux/app_state.dart';
import 'package:business/redux/links/actions/open_link_update_action.dart';
import 'package:business/redux/links/actions/start_link_action.dart';
import 'package:business/redux/links/actions/stop_link_action.dart';
import 'package:business/wyrm/link_update.dart';
import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/backups_read.dart';
import 'package:models/link_direction.dart';
import 'package:models/link_group.dart';
import 'package:models/link_info.dart';
import 'package:models/link_state.dart';
import 'package:models/links_tab.dart';
import 'package:models/package_info.dart';
import 'package:models/package_kind.dart';
import 'package:models/quarantine_entry.dart';
import 'package:models/update_next.dart';
import 'package:models/update_report.dart';
import 'package:models/update_result.dart';
import 'package:models/update_stage.dart';
import 'package:ui/forms/param_form.dart';
import 'package:ui/models/disabled.dart';
import 'package:ui/pages/links_data.dart';

import '../common/forms.dart';
import 'link_install_mappers.dart';
import 'rights_mappers.dart';

// Links: one exhaustive map per domain enum to the `ui` enum that draws
// it, both ways where a control reports a `ui` value back
// (studio-rules §3).

extension LinksTabUi on LinksTab {
  LinksTabKey get ui => switch (this) {
    LinksTab.local => LinksTabKey.local,
    LinksTab.updates => LinksTabKey.updates,
    LinksTab.remote => LinksTabKey.remote,
    LinksTab.quarantine => LinksTabKey.quarantine,
  };
}

extension LinksTabKeyDomain on LinksTabKey {
  LinksTab get domain => switch (this) {
    LinksTabKey.local => LinksTab.local,
    LinksTabKey.updates => LinksTab.updates,
    LinksTabKey.remote => LinksTab.remote,
    LinksTabKey.quarantine => LinksTab.quarantine,
  };
}

/// [l] as its row and inspector draw it, as [r] reads it.
LinkData linkDataOf(Selectors r, LinkInfo l) {
  final pkg = r.packageRunBy(l);
  final points = r.restorePointsOfLink(l.id).length;
  return LinkData(
    id: l.id,
    driver: l.driver,
    mode: l.mode.ui,
    state: r.stateOfLink(l)?.ui ?? LinkStateWord.unknown,
    package: pkg?.data(
      peers: r.linksOfPackage(pkg.name).length,
      restorePoints: points,
    ),
    device: l.device,
    note: l.note,
    certificateCn: l.certificateCn,
    restorePoints: points,
    reason: r.linkConfigReason(l.id)?.disabled,
    twoWay: r.directionOfLink(l) == LinkDirection.both,
  );
}

/// The tabs of Links with their counts, as [r] reads them (Updates only
/// where updates are shown).
List<LinksTabData> linksTabsOf(Selectors r) => [
  LinksTabData(LinksTabKey.local, r.localLinks.length),
  if (r.showsUpdates) LinksTabData(LinksTabKey.updates, r.updateCount),
  LinksTabData(LinksTabKey.remote, r.remoteLinks.length),
  LinksTabData(LinksTabKey.quarantine, r.quarantined.length),
];

/// The connections that wait in Quarantine as their rows, as [r] reads
/// them: each with the form of its `approve` and why the user may not
/// decide.
List<QuarantineData> quarantineDataOf(Selectors r) => [
  for (final q in r.quarantined)
    q.data(
      fields: switch (r.quarantine.forms[q.node]) {
        final specs? => paramFields(specs),
        null => null,
      },
      reason: r.quarantineReason(q.node)?.disabled,
    ),
];

extension LinkActAction on LinkAct {
  /// What this action card of [link] starts when it runs at once; null for
  /// the others (they open a dialog or ask first, in `LinksScreen`, or are
  /// done on the device) and with no link selected.
  ReduxAction<AppState>? actionFor(String? link) {
    if (link == null) {
      return null;
    }
    return switch (this) {
      LinkAct.stop => StopLinkAction(link),
      LinkAct.start => StartLinkAction(link),
      LinkAct.updateTo || LinkAct.updateFromFile => OpenLinkUpdateAction(link),
      LinkAct.versions => OpenLinkUpdateAction(link, follow: true),
      LinkAct.log ||
      LinkAct.params ||
      LinkAct.history ||
      LinkAct.secrets ||
      LinkAct.grant ||
      LinkAct.grants ||
      LinkAct.backup ||
      LinkAct.remove ||
      LinkAct.removeForGood ||
      LinkAct.deauthorize ||
      LinkAct.builtIn ||
      LinkAct.deviceRun ||
      LinkAct.deviceUpgrade => null,
    };
  }
}

/// The links that run here by where their data goes (ADR 0056), as [r]
/// reads them: Devices, Outputs, Site services, the groups that hold one.
IList<LinksGroupData> linkGroupsDataOf(Selectors r) => [
  for (final g in r.localLinkGroups)
    LinksGroupData(
      g.group.ui,
      [for (final l in g.links) linkDataOf(r, l)].lock,
    ),
].lock;

extension LinkGroupUi on LinkGroup {
  LinksGroupKey get ui => switch (this) {
    LinkGroup.devices => LinksGroupKey.devices,
    LinkGroup.outputs => LinksGroupKey.outputs,
    LinkGroup.siteServices => LinksGroupKey.siteServices,
  };
}

extension LinksGroupKeyDomain on LinksGroupKey {
  LinkGroup get domain => switch (this) {
    LinksGroupKey.devices => LinkGroup.devices,
    LinksGroupKey.outputs => LinkGroup.outputs,
    LinksGroupKey.siteServices => LinkGroup.siteServices,
  };
}

extension LinkStateUi on LinkState {
  LinkStateWord get ui => switch (this) {
    LinkState.installed => LinkStateWord.installed,
    LinkState.starting => LinkStateWord.starting,
    LinkState.connected => LinkStateWord.connected,
    LinkState.stopping => LinkStateWord.stopping,
    LinkState.stopped => LinkStateWord.stopped,
    LinkState.failed => LinkStateWord.failed,
  };
}

extension UpdateNextUi on UpdateNext {
  LinkUpdateNext get ui => switch (this) {
    UpdateNext.update => LinkUpdateNext.update,
    UpdateNext.file => LinkUpdateNext.file,
    UpdateNext.rollback => LinkUpdateNext.rollback,
    UpdateNext.log => LinkUpdateNext.log,
    UpdateNext.open => LinkUpdateNext.open,
  };
}

/// A moment of the broker's clock, in Unix seconds.
DateTime _at(int seconds) =>
    DateTime.fromMillisecondsSinceEpoch(seconds * 1000, isUtc: true);

extension UpdateReportUi on UpdateReport {
  LinkUpdateReport get ui => LinkUpdateReport(
    from: from,
    to: to,
    at: _at(at),
    end: switch (result) {
      null => null,
      UpdateResult.checking => const LinkUpdateChecking(),
      UpdateResult.ok => const LinkUpdateOk(),
      UpdateResult.rolledBack => const LinkUpdateRolledBack(),
      UpdateResult.failed => const LinkUpdateFailed(),
      // the broker's own word for an end this Studio does not know
      UpdateResult.unknown => LinkUpdateUnknown(resultWord),
    },
    kept: kept,
    added: added,
    gone: gone,
    newKeys: newKeys.unlock,
    goneKeys: goneKeys.unlock,
    reason: reason,
    links: links.unlock,
    restorePoint: restorePoint,
  );
}

extension PackageInfoUi on PackageInfo {
  /// Its words on a link's row and inspector; [peers] links run it,
  /// [restorePoints] of the link are kept.
  LinkPackageData data({required int peers, required int restorePoints}) =>
      LinkPackageData(
        name: name,
        version: version,
        source: source,
        sha256: sha256,
        wasm: kind == PackageKind.wasm,
        latest: latest,
        updateAvailable: updateAvailable,
        versions: lastUpdate != null,
        checking: lastUpdate?.result == UpdateResult.checking,
        peers: peers,
      );
}

extension QuarantineEntryUi on QuarantineEntry {
  /// Its row and inspector; [fields] the form of its `approve`, [reason]
  /// why the user may not decide (neither for an entry that was not
  /// read: no Authorize is offered for it).
  QuarantineData data({List<ParamFieldVm>? fields, Disabled? reason}) =>
      switch (this) {
        QuarantineLink(
          :final node,
          :final cn,
          :final firstSeen,
          :final deauthorized,
        ) =>
          QuarantineLinkData(
            node: node,
            cn: cn,
            firstSeen: firstSeen,
            deauthorized: deauthorized,
            fields: fields,
            reason: reason,
          ),
        QuarantineBroker(
          :final node,
          :final cn,
          :final firstSeen,
          :final via,
          :final key,
        ) =>
          QuarantineBrokerData(
            node: node,
            cn: cn,
            firstSeen: firstSeen,
            via: via.unlock,
            key: key,
            fields: fields,
            reason: reason,
          ),
        QuarantineNotRead(:final node, :final cn) => QuarantineNotReadData(
          node: node,
          cn: cn,
        ),
      };
}

extension LinkUpdateUi on LinkUpdate {
  LinkUpdateData get ui {
    final p = package;
    return LinkUpdateData(
      name: p.name,
      version: p.version,
      stage: switch (stage) {
        UpdateStage.review => const LinkUpdateReviewStage(),
        UpdateStage.points => const LinkUpdatePointsStage(),
        UpdateStage.progress => LinkUpdateProgressStage(
          checked: answered ? p.lastUpdate?.ui : null,
        ),
        UpdateStage.result => switch (p.lastUpdate) {
          final r? => LinkUpdateResultStage(r.ui),
          // `LinkUpdate.stage` is a result only with a last update; were
          // there none, nothing has ended yet
          null => const LinkUpdateProgressStage(),
        },
      },
      links: links,
      latest: p.latest,
      official: official,
      wasm: p.kind == PackageKind.wasm,
      title: title,
      summary: summary,
      takePoint: takePoint,
      autoRollback: autoRollback,
      acceptNew: acceptNew,
      changesState: p.changesState,
      stateFormat: p.state,
      asks: asks,
      said: said,
      busy: busy,
      rollingBack: rollingBack,
      kept: switch (p.previous) {
        final v? => LinkKeptVersion(
          version: v,
          until: _at(p.keepUntil),
          offered: offersRollBack,
          allowed: canRollBack,
        ),
        // both need a kept version (`LinkUpdate.offersRollBack`,
        // `canRollBack`)
        null => null,
      },
      points: [
        for (final lp in points)
          LinkPointData(
            link: lp.link,
            version: lp.point.version,
            at: _at(lp.point.at),
            size: lp.point.size,
          ),
      ],
      queue: queue,
      reason: reason?.disabled,
      next: next?.ui,
    );
  }
}

extension BackupsReadOff on BackupsRead {
  /// Why no backup is offered; null when one is.
  BackupsOff? get off => switch (this) {
    BackupsRead.read => null,
    BackupsRead.absent => BackupsOff.absent,
    BackupsRead.unreadable => BackupsOff.unreadable,
    BackupsRead.unknown => BackupsOff.notReadYet,
    BackupsRead.failed => BackupsOff.readFailed,
  };
}
