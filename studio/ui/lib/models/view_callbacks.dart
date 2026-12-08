import 'package:flutter/widgets.dart';

import '../views/catalog/part_data.dart';

// The callbacks of a WYRM view's catalog widgets (studio-rules §7): what a
// bound part builds from its values, and how a container lays out its
// children.

/// Builds a part from the values of its bound properties, in the order of
/// its `props`.
typedef ViewBound = Widget Function(
  BuildContext context,
  List<ViewDatum> values,
);

/// What of the values of a bound part decides whether it builds again (a
/// container: the names of its instances).
typedef ViewBoundKey = Object? Function(List<ViewDatum> values);

/// Lays out the children of a container.
typedef ViewLayout = Widget Function(List<Widget> children);

/// Asks the viewer whether to run [action] (a dialog, or a test's answer).
typedef ViewConfirm<A> = Future<bool> Function(BuildContext context, A action);

/// The time now (a test passes its own clock).
typedef Now = DateTime Function();
