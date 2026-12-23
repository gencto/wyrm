import 'package:business/redux/app_state.dart';
import 'package:business/wyrm/views/view_shell.dart';
import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/view_alarm_level.dart';
import 'package:models/view_artifact.dart';
import 'package:models/view_check.dart';
import 'package:models/view_check_level.dart';
import 'package:models/view_result.dart';
import 'package:models/views_density.dart';
import 'package:models/views_tab.dart';
import 'package:models/views_width.dart';
import 'package:ui/artifacts/artifact_port.dart';
import 'package:ui/charts/trend.dart';
import 'package:ui/models/tone.dart';
import 'package:ui/pages/views_lab_data.dart';
import 'package:ui/views/view_checks.dart';
import 'package:ui/views/view_project_shell.dart';
import 'package:ui/views/view_result_vm.dart';
import 'package:ui/views/view_stage.dart';
import 'package:ui/views/view_style.dart';

// The views lab's state (business) as its page draws it (ui), and back.

extension ViewsWidthLab on ViewsWidth {
  LabWidth get lab => switch (this) {
    ViewsWidth.desktop => LabWidth.desktop,
    ViewsWidth.panel => LabWidth.panel,
    ViewsWidth.phone => LabWidth.phone,
  };
}

extension LabWidthDomain on LabWidth {
  ViewsWidth get domain => switch (this) {
    LabWidth.desktop => ViewsWidth.desktop,
    LabWidth.panel => ViewsWidth.panel,
    LabWidth.phone => ViewsWidth.phone,
  };
}

extension ViewsDensityLab on ViewsDensity {
  LabDensity get lab => switch (this) {
    ViewsDensity.auto => LabDensity.auto,
    ViewsDensity.desktop => LabDensity.desktop,
    ViewsDensity.panel => LabDensity.panel,
    ViewsDensity.phone => LabDensity.phone,
    ViewsDensity.kiosk => LabDensity.kiosk,
  };
}

extension LabDensityDomain on LabDensity {
  ViewsDensity get domain => switch (this) {
    LabDensity.auto => ViewsDensity.auto,
    LabDensity.desktop => ViewsDensity.desktop,
    LabDensity.panel => ViewsDensity.panel,
    LabDensity.phone => ViewsDensity.phone,
    LabDensity.kiosk => ViewsDensity.kiosk,
  };
}

extension ViewsTabLab on ViewsTab {
  LabTab get lab => switch (this) {
    ViewsTab.checks => LabTab.checks,
    ViewsTab.a2ui => LabTab.a2ui,
    ViewsTab.data => LabTab.data,
  };
}

extension LabTabDomain on LabTab {
  ViewsTab get domain => switch (this) {
    LabTab.checks => ViewsTab.checks,
    LabTab.a2ui => ViewsTab.a2ui,
    LabTab.data => ViewsTab.data,
  };
}

/// The mark of a line of a view's checks.
extension ViewCheckLevelTone on ViewCheckLevel {
  Tone get tone => switch (this) {
    ViewCheckLevel.ok => Tone.good,
    ViewCheckLevel.warn => Tone.warn,
    ViewCheckLevel.bad => Tone.bad,
  };
}

/// The colour of a menu item's alarm badge.
extension ViewAlarmLevelState on ViewAlarmLevel {
  ViewState get state => switch (this) {
    ViewAlarmLevel.warn => ViewState.warn,
    ViewAlarmLevel.bad => ViewState.alarm,
  };
}

/// The page on screen and the project around it, as the lab's stage and a
/// preview window draw them: the frame's clock at the state's time, and
/// whether an action of the page runs or the lab is still opening.
ViewStageVm viewStageOf(Selectors r, {required TrendFormat format}) {
  final views = r.views;
  final doc = views.doc;
  return ViewStageVm(
    surfaceId: doc.surfaceId ?? '',
    messages: doc.lines.lock,
    data: views.data,
    format: format,
    shell: views.shell?.vm(r.clock.now),
    busy: r.waiting.runView,
    opening: r.waiting.viewsLab,
    artifact: views.artifact?.vm,
  );
}

/// An HTML page as its place is given it.
extension ArtifactPlaced on ViewArtifact {
  ArtifactVm get vm => ArtifactVm(
    file: file,
    reads: reads.unlockView,
    writes: writes.unlockView,
    queries: queries.unlockView,
    allowWrites: allowWrites,
  );
}

/// A line of the Checks tab.
extension ViewCheckLine on ViewCheck {
  ViewCheckVm get vm =>
      ViewCheckVm(tone: level.tone, text: text, where: part ?? key ?? '');
}

/// The project's frame and menu (business) as the shell draws them (ui).
extension ViewShellDrawn on ViewShell {
  /// The shell at the time [now], to the minute: the frame's clock moves
  /// once a minute, and the shell stays equal in between.
  ViewProjectVm vm(DateTime now) => ViewProjectVm(
    title: title,
    items: [for (final i in items) i.vm],
    crumbs: crumbs.unlock,
    clock: now.subtract(
      Duration(
        seconds: now.second,
        milliseconds: now.millisecond,
        microseconds: now.microsecond,
      ),
    ),
    alarms: alarms,
    alarmText: alarmText,
    rotation: rotation,
    rotationAt: rotationAt,
  );
}

/// A menu entry: a page (its link is what a tap reports) or a group.
extension ViewNavEntryDrawn on ViewNavEntry {
  ViewNavItemVm get vm => ViewNavItemVm(
    id: link ?? '',
    label: label,
    selected: selected,
    badge: badge.count,
    badgeState: badge.worst.state,
    children: [for (final c in children) c.vm],
  );
}

/// What the last action of a view did, for the lab to say.
ViewResultVm? viewResultVmOf(ViewResult? r) => switch (r) {
  ViewResultWrote(:final key, :final shown) => ViewWroteVm(
    key: key,
    shown: shown,
  ),
  ViewResultRan(:final key, :final action, :final answer) => ViewRanVm(
    key: key,
    action: action,
    answer: answer,
  ),
  ViewResultNoPage(:final page) => ViewNoPageVm(page: page),
  ViewResultBadParam(:final page) => ViewBadParamVm(page: page),
  null => null,
};
