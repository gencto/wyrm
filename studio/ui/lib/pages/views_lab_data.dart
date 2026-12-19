import 'package:localization/localization.dart';

import '../theme/sizes.dart';
import '../views/view_style.dart';

/// The frame the views lab draws a surface in.
enum LabWidth {
  desktop,

  /// A 10" panel.
  panel,
  phone;

  String get label => switch (this) {
    desktop => S.current.viewsWidthDesktop,
    panel => S.current.viewsWidthPanel,
    phone => S.current.viewsWidthPhone,
  };

  /// The frame's width; null: the whole stage.
  double? get frame => switch (this) {
    desktop => null,
    panel => AppSizes.viewsLabPanel,
    phone => AppSizes.viewsLabPhone,
  };
}

/// The density the views lab draws a surface at: the one the frame's width
/// gives ([auto]), or one chosen.
enum LabDensity {
  auto,
  desktop,
  panel,
  phone,
  kiosk;

  String get label => switch (this) {
    auto => S.current.viewsDensityAuto,
    desktop => S.current.viewsWidthDesktop,
    panel => S.current.viewsDensityPanel,
    phone => S.current.viewsWidthPhone,
    kiosk => S.current.viewsDensityKiosk,
  };

  /// The density of a frame [width] wide.
  ViewDensity at(double width) => switch (this) {
    auto => .forWidth(width),
    desktop => .desktop,
    panel => .panel,
    phone => .phone,
    kiosk => .kiosk,
  };
}

/// The tabs of the views lab's right side.
enum LabTab {
  checks,

  /// The messages as sent.
  a2ui,
  data;

  String get label => switch (this) {
    checks => S.current.viewsTabChecks,
    a2ui => S.current.viewsTabMessages,
    data => S.current.viewsTabData,
  };
}
