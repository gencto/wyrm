import 'package:business/redux/selectors.dart';
import 'package:business/wyrm/shell.dart';
import 'package:models/change_op.dart';
import 'package:models/change_side.dart';
import 'package:models/site_choice.dart';
import 'package:models/site_reach.dart';
import 'package:models/site_relation.dart';
import 'package:models/stale_note.dart';
import 'package:models/stale_reason.dart';
import 'package:models/step_up_deed.dart';
import 'package:models/workspace.dart';
import 'package:ui/models/change_words.dart';
import 'package:ui/shell/studio_frame.dart';
import 'package:ui/shell/top_bar.dart';

import 'icon_mappers.dart';
import 'rights_mappers.dart';

/// A workspace as the rail draws it.
extension WorkspaceTabOf on Workspace {
  WorkspaceTab get tab => switch (this) {
    Workspace.explorer => .explorer,
    Workspace.links => .links,
    Workspace.flows => .flows,
    Workspace.views => .views,
    Workspace.history => .history,
    Workspace.access => .access,
    Workspace.sites => .sites,
    Workspace.assistant => .assistant,
    Workspace.system => .system,
  };
}

/// A tab of the rail as the workspace it shows.
extension WorkspaceTabWorkspace on WorkspaceTab {
  Workspace get workspace => switch (this) {
    WorkspaceTab.explorer => .explorer,
    WorkspaceTab.links => .links,
    WorkspaceTab.flows => .flows,
    WorkspaceTab.views => .views,
    WorkspaceTab.history => .history,
    WorkspaceTab.access => .access,
    WorkspaceTab.sites => .sites,
    WorkspaceTab.assistant => .assistant,
    WorkspaceTab.system => .system,
  };
}

extension SiteChoiceVmOf on SiteChoice {
  /// [reach]: whether its broker answers.
  SiteChoiceVm vm({required SiteReach reach}) => SiteChoiceVm(
    site: site,
    state: reach.mark,
    tie: switch (relation) {
      SiteRelation.self => .self,
      SiteRelation.downstream => .downstream,
      SiteRelation.upstream => .upstream,
    },
    via: via,
  );
}

extension SiteChoiceVmsOf on Iterable<SiteChoice> {
  /// The switcher's rows; [reaches] says whether each site's broker
  /// answers (a site it does not name is unknown).
  List<SiteChoiceVm> vms({required Map<String, SiteReach> reaches}) => [
    for (final c in this) c.vm(reach: reaches[c.site] ?? SiteReach.unknown),
  ];
}

extension StaleNoteVm on StaleNote {
  /// The shell's banner for what is not live.
  StaleNoticeVm get vm => StaleNoticeVm(
    switch (reason) {
      StaleReason.lost => StaleCause.lost,
      StaleReason.away => StaleCause.away,
      StaleReason.cached => StaleCause.cached,
    },
    since: since,
    now: now,
  );
}

extension SiteReachMark on SiteReach {
  SiteMark get mark => switch (this) {
    SiteReach.reached => SiteMark.up,
    SiteReach.away => SiteMark.away,
    SiteReach.unknown => SiteMark.unknown,
  };
}

extension ChangeOpTagOf on ChangeOp {
  ChangeOpTag get tag => switch (this) {
    ChangeOp.edit => .edit,
    ChangeOp.add => .add,
    ChangeOp.remove => .remove,
  };
}

extension ChangeSideVmOf on ChangeSide {
  ChangeSideVm get vm => switch (this) {
    ChangeSideText(:final text) => .text(text),
    ChangeSideNone() => const .none(),
    ChangeSideRev(:final rev) => .rev(rev),
    ChangeSideParams(:final values, :final rev) => .params([
      for (final v in values)
        ParamSideVm(v.name, value: v.text, list: v.list?.unlockView),
    ], rev: rev),
    ChangeSideFlag(:final on) => .flag(on: on),
    ChangeSideKeys(:final count) => .keys(count),
  };
}

extension StepUpDeedVmOf on StepUpDeed {
  StepUpDeedVm get vm => switch (this) {
    StepUpDeedSet(:final name) => .set(name),
    StepUpDeedAction(:final name) => .action(name),
    StepUpDeedChange(:final op, :final field, :final to) => .change(
      op: op.tag,
      field: field,
      to: to.vm,
    ),
    StepUpDeedAddUser(:final name) => .account(.addUser, name),
    StepUpDeedRemoveUser(:final name) => .account(.removeUser, name),
    StepUpDeedSetRoles(:final name) => .account(.setRoles, name),
    StepUpDeedSetPassword(:final name) => .account(.setPassword, name),
    StepUpDeedDisableUser(:final name) => .account(.disableUser, name),
    StepUpDeedEnableUser(:final name) => .account(.enableUser, name),
    StepUpDeedRemoveDevice() => const .account(.removeDevice),
    StepUpDeedAddViewer(:final name) => .account(.addViewer, name),
    StepUpDeedEnableViewer(:final name) => .account(.enableViewer, name),
    StepUpDeedDisableViewer(:final name) => .account(.disableViewer, name),
    StepUpDeedRemoveViewer(:final name) => .account(.removeViewer, name),
  };
}

extension ReviewCardDataOf on ReviewCard {
  ReviewCardData get data => ReviewCardData(
    id: change.id,
    op: change.op.tag,
    key: change.key,
    field: change.field,
    from: change.from.vm,
    to: change.to.vm,
    level: change.level.access,
    have: have.access,
    allowed: allowed,
  );
}

extension ReviewAnsweredDataOf on ReviewAnswered {
  ReviewAnsweredData get data =>
      ReviewAnsweredData(id: id, title: title, key: key);
}

/// The links the top bar's search offers.
List<SearchLinkVm> searchLinksOf(Selectors r) => [
  for (final id in r.links.view)
    SearchLinkVm(id: id, driver: r.links.table[id]?.driver),
];

extension SearchNodeVmOf on SearchNode {
  SearchNodeVm get vm => SearchNodeVm(key: key, title: title, icon: glyph.icon);
}
