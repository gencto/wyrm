import 'package:models/view_alarm_level.dart';
import 'package:models/view_check_level.dart';
import 'package:models/views_density.dart';
import 'package:models/views_tab.dart';
import 'package:models/views_width.dart';
import 'package:ui/models/tone.dart';
import 'package:ui/pages/views_lab_data.dart';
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
