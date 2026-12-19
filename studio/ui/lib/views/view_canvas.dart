import 'package:material_ui/material_ui.dart';

import 'catalog/part_data.dart' show ViewBox;
import 'view_placed.dart';

/// The page of a mimic (`Canvas` of `wyrm:views`,
/// docs/design/specs/views-builder.md, phase 9): a sheet of a fixed size
/// with its children where their boxes say, drawn in the order of the
/// list (a later one over an earlier one). The sheet is scaled to the
/// width it is given, with everything on it, so a mimic keeps its
/// proportions on any screen.
class ViewCanvas extends StatelessWidget {
  const ViewCanvas({
    required this.width,
    required this.height,
    required this.boxes,
    required this.children,
    this.ids = const [],
    super.key,
  });

  /// The sheet's size, in its own units; null or not above zero: the
  /// width it is given, and as high as it is wide.
  final double? width;
  final double? height;

  /// The box of each child, by its index; a child without one is not
  /// drawn.
  final List<ViewBox> boxes;
  final List<Widget> children;

  /// The id of each child, by its index: the builder drags them by it.
  final List<String> ids;

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, room) {
      final w = switch (width) {
        final w? when w > 0 => w,
        _ => room.maxWidth,
      };
      final h = switch (height) {
        final h? when h > 0 => h,
        _ => w,
      };
      return SizedBox(
        width: room.maxWidth,
        height: room.maxWidth * h / w,
        child: FittedBox(
          fit: .fill,
          child: SizedBox(
            width: w,
            height: h,
            child: Stack(
              children: [
                for (final (i, child) in children.indexed)
                  if (boxes.elementAtOrNull(i) case final box?)
                    ViewPlaced(
                      key: ValueKey('box-$i'),
                      id: ids.elementAtOrNull(i),
                      box: box,
                      grid: ViewBoxGrid.canvas,
                      others: [
                        for (final (j, other) in boxes.indexed)
                          if (j != i && j < children.length) other,
                      ],
                      sheet: Size(w, h),
                      child: child,
                    ),
              ],
            ),
          ),
        ),
      );
    },
  );
}
