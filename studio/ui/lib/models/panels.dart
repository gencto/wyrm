import 'package:flutter/widgets.dart';

import '../containers/side_panels.dart';

/// A key pressed on a panel's drag handle (an arrow moves its edge): how
/// it was handled.
typedef PanelKeyPressed = KeyEventResult Function(KeyEvent event);

/// The side panel [side] was dragged to [width] (logical pixels).
typedef PanelResized = void Function(PanelSide side, double width);

/// What [PanelResized] reports, as one value: a view-model's callback
/// takes a `ValueChanged<PanelWidth>`.
final class PanelWidth {
  const PanelWidth(this.side, this.width);

  final PanelSide side;
  final double width;
}
