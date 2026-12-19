import 'package:material_ui/material_ui.dart';

import '../theme/sizes.dart';
import 'catalog/part_data.dart' show ViewBox;
import 'view_placed.dart';

/// `Stack` of `wyrm:views` (docs/design/specs/genui-views.md §3.6): its
/// children one over another inside its own area, each where its box
/// says in percent of that area, drawn in the order of the list. A child
/// without a box fills the area (a picture under the values). The
/// children keep their own size of type: nothing is scaled.
class ViewStack extends StatelessWidget {
  const ViewStack({
    required this.boxes,
    required this.children,
    this.ids = const [],
    this.ratio,
    super.key,
  });

  /// The whole of a side, in a box's units.
  static const whole = 100.0;

  static const _all = ViewBox(x: 0, y: 0, w: whole, h: whole);

  /// The box of each child in percent, by its index.
  final List<ViewBox> boxes;
  final List<Widget> children;

  /// The id of each child, by its index: the builder drags them by it.
  final List<String> ids;

  /// Width over height where the stack's height is not given (in a
  /// column, in a cell as high as its content); 16:9 without it.
  final double? ratio;

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, room) {
      final width = room.maxWidth;
      final height = room.hasBoundedHeight
          ? room.maxHeight
          : width /
                switch (ratio) {
                  final r? when r > 0 => r,
                  _ => AppSizes.viewStackRatio,
                };
      // the box of each child: its own, or the whole area
      final placed = [
        for (final (i, _) in children.indexed)
          switch (boxes.elementAtOrNull(i)) {
            final b? when b.w > 0 && b.h > 0 => b,
            _ => _all,
          },
      ];
      return SizedBox(
        width: width,
        height: height,
        child: Stack(
          children: [
            for (final (i, child) in children.indexed)
              ViewPlaced(
                key: ValueKey('box-$i'),
                id: ids.elementAtOrNull(i),
                box: placed[i],
                grid: ViewBoxGrid.stack,
                unitX: width / whole,
                unitY: height / whole,
                others: [
                  for (final (j, other) in placed.indexed)
                    if (j != i) other,
                ],
                sheet: const Size(whole, whole),
                child: child,
              ),
          ],
        ),
      );
    },
  );
}
