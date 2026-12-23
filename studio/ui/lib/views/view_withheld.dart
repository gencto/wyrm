import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';

import '../theme/extensions/colors.dart';
import '../theme/radii.dart';
import '../theme/typography.dart';

/// A surface in which some parts have no values on purpose: the picture of
/// a page nobody accepted, for the program that proposed it (ADR 0079).
class ViewWithheldScope extends InheritedWidget {
  const ViewWithheldScope({
    required this.parts,
    required super.child,
    super.key,
  });

  /// The ids of the parts.
  final Set<String> parts;

  /// Whether the values of the part [id] are withheld here.
  static bool holds(BuildContext context, String id) =>
      context
          .dependOnInheritedWidgetOfExactType<ViewWithheldScope>()
          ?.parts
          .contains(id) ??
      false;

  @override
  bool updateShouldNotify(ViewWithheldScope old) => old.parts != parts;
}

/// The part [id] of a surface: marked where its values are withheld, so
/// nobody takes an empty gauge for one of a dead point; else its [child]
/// and nothing more.
class ViewWithheld extends StatelessWidget {
  const ViewWithheld({required this.id, required this.child, super.key});

  final String id;
  final Widget child;

  @override
  Widget build(BuildContext context) {
    if (!ViewWithheldScope.holds(context, id)) {
      return child;
    }
    final c = context.colors;
    return Stack(
      fit: .passthrough,
      children: [
        DecoratedBox(
          position: .foreground,
          decoration: BoxDecoration(
            borderRadius: Radii.segment,
            border: Border.all(color: c.warn),
          ),
          child: child,
        ),
        Positioned(
          top: 0,
          right: 0,
          child: ColoredBox(
            color: c.warn,
            child: Text(
              S.current.viewsWithheld,
              style: boardText(size: FontSizes.sm, color: c.ground0),
            ),
          ),
        ),
      ],
    );
  }
}
