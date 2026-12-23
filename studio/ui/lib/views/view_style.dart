import 'package:flutter/widgets.dart';

import '../charts/trend.dart';
import '../theme/extensions/colors.dart';
import '../theme/typography.dart';

/// Where a view is shown (docs/design/specs/genui-views.md §3.2, board
/// `GenStyle`). The density comes from here, never from the document: the
/// catalog widgets read it from [ViewScope].
enum ViewDensity {
  /// A desk with a pointer: values 24 px, buttons 40, header 56, gap 12.
  desktop(
    value: 24,
    button: 40,
    header: 56,
    gap: 12,
    type: ViewTypes.desktop,
    pad: 16,
  ),

  /// A touch panel of 10–15": values 34, buttons 56, header 68, gap 16;
  /// the menu is a row of tabs 52 high.
  panel(
    value: 34,
    button: 56,
    header: 68,
    gap: 16,
    type: ViewTypes.panel,
    pad: 20,
  ),

  /// A phone: values 22, buttons 56, the menu is a bottom bar.
  phone(
    value: 22,
    button: 56,
    header: 56,
    gap: 12,
    type: ViewTypes.phone,
    pad: 14,
  ),

  /// A wall screen: as [panel], the menu hidden.
  kiosk(
    value: 34,
    button: 56,
    header: 68,
    gap: 16,
    type: ViewTypes.kiosk,
    pad: 20,
  );

  const ViewDensity({
    required this.value,
    required this.button,
    required this.header,
    required this.gap,
    required this.type,
    required this.pad,
  });

  /// The size of a value's figures at size `m`, and the scale of a
  /// symbol.
  final double value;

  /// The height of a button, a switch row, a slider row.
  final double button;

  /// The height of the frame's header.
  final double header;

  /// The gap between parts.
  final double gap;

  /// The font sizes of a view shown here.
  final ViewType type;

  /// The padding inside a card.
  final double pad;

  /// The density of a surface [width] wide: a phone below 600, a panel up
  /// to 1100, a desktop above.
  static ViewDensity forWidth(double width) => width < 600
      ? phone
      : width <= 1100
      ? panel
      : desktop;

  /// Stacked instead of side by side: a `Row` of the document becomes a
  /// column.
  bool get narrow => this == phone;
}

/// The `size` a document may choose on Value, Gauge and Symbol.
enum ViewSize {
  s('s', 0.75),
  m('m', 1),
  l('l', 1.5);

  const ViewSize(this.wire, this.scale);

  /// The name in a document.
  final String wire;

  /// The scale of a symbol at this size.
  final double scale;

  /// The size [name] stands for; [m] for anything else.
  static ViewSize fromWire(String? name) =>
      values.where((v) => v.wire == name).firstOrNull ?? m;

  /// The size of a value's figures at this size where [density] shows it.
  FontSize figuresIn(ViewDensity density) => switch (this) {
    s => density.type.figureS,
    m => density.type.figureM,
    l => density.type.figureL,
  };
}

/// What a value or a symbol says about its point. The colours are fixed
/// (after ISA-101, §3.2): colour means state, never decoration.
enum ViewState {
  /// A value in its range: `text1`.
  normal,

  /// Running, on: `good`.
  on,

  /// A warn limit crossed, or an uncertain value: `warn`.
  warn,

  /// A bad limit crossed, a fault, an active alarm: `bad`.
  alarm,

  /// Stopped, no data, not readable: `muted`.
  off;

  /// The state a document names (`normal`, `on`, `warn`, `alarm`, `off`:
  /// the names of the cases); null for a name that is none.
  static ViewState? fromWire(String? name) =>
      values.where((s) => s.name == name).firstOrNull;

  Color of(AppColors c) => switch (this) {
    normal => c.text1,
    on => c.good,
    warn => c.warn,
    alarm => c.bad,
    off => c.muted,
  };

  /// The worse of two states, for a badge or a card.
  ViewState worse(ViewState other) => _rank > other._rank ? this : other;

  int get _rank => switch (this) {
    alarm => 3,
    warn => 2,
    _ => 0,
  };
}

/// What the page hands down to every catalog widget of a surface: the
/// density of where it is shown and how times are written.
class ViewScope extends InheritedWidget {
  const ViewScope({
    required this.density,
    required this.format,
    required super.child,
    this.network = true,
    super.key,
  });

  final ViewDensity density;
  final TrendFormat format;

  /// A part may read an address the document names. False for a document
  /// nobody accepted: to show it must send no request (ADR 0058).
  final bool network;

  static ViewScope of(BuildContext context) =>
      context.dependOnInheritedWidgetOfExactType<ViewScope>()!;

  /// The density here; a desktop outside a surface (a gallery, a test of
  /// one widget).
  static ViewDensity densityOf(BuildContext context) =>
      context.dependOnInheritedWidgetOfExactType<ViewScope>()?.density ??
      .desktop;

  /// Whether a part here may read an address ([network]); true outside a
  /// surface.
  static bool networkOf(BuildContext context) =>
      context.dependOnInheritedWidgetOfExactType<ViewScope>()?.network ?? true;

  @override
  bool updateShouldNotify(ViewScope old) =>
      old.density != density || old.format != format || old.network != network;
}
