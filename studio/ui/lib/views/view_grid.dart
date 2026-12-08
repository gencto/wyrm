import 'package:material_ui/material_ui.dart';

import 'catalog/part_data.dart' show ViewCell;
import 'view_style.dart';

/// The grid of a dashboard page (`Grid` of `wyrm:views`,
/// docs/design/specs/views-builder.md): 12 columns, the children placed
/// row after row. A child that does not fit the rest of a row starts the
/// next one. Which width of a cell counts is the density's: a panel takes
/// `tablet`, a phone `phone` (the whole row without it).
class ViewGrid extends StatelessWidget {
  const ViewGrid({required this.cells, required this.children, super.key});

  /// The cell of each child, by its index; a child without one takes a
  /// whole row.
  final List<ViewCell> cells;
  final List<Widget> children;

  /// The height of one row of a cell with `h`, by density.
  static double rowHeight(ViewDensity d) => d.button * 2;

  /// The columns the cell [c] takes at the density [d].
  static int span(ViewCell c, ViewDensity d) => switch (d) {
    .desktop || .kiosk => c.w,
    .panel => c.tablet ?? c.w,
    .phone => c.phone ?? ViewCell.columns,
  };

  /// The children's indexes by row: a row holds at most 12 columns.
  static List<List<int>> rows(List<int> spans) {
    final rows = <List<int>>[];
    var used = ViewCell.columns;
    for (final (i, span) in spans.indexed) {
      if (used + span > ViewCell.columns) {
        rows.add([]);
        used = 0;
      }
      rows.last.add(i);
      used += span;
    }
    return rows;
  }

  @override
  Widget build(BuildContext context) {
    final d = ViewScope.densityOf(context);
    ViewCell cell(int i) => cells.elementAtOrNull(i) ?? const ViewCell();
    final spans = [for (var i = 0; i < children.length; i++) span(cell(i), d)];
    return LayoutBuilder(
      builder: (context, box) {
        // One column's width: 12 of them and 11 gaps fill the row.
        final column =
            (box.maxWidth - d.gap * (ViewCell.columns - 1)) / ViewCell.columns;
        double width(int span) => column * span + d.gap * (span - 1);
        return Column(
          crossAxisAlignment: .start,
          mainAxisSize: .min,
          spacing: d.gap,
          children: [
            for (final row in rows(spans))
              Row(
                crossAxisAlignment: .start,
                spacing: d.gap,
                children: [
                  for (final i in row)
                    SizedBox(
                      key: ValueKey('cell-$i'),
                      width: width(spans[i]),
                      height: switch (cell(i).h) {
                        final h? => rowHeight(d) * h + d.gap * (h - 1),
                        null => null,
                      },
                      child: children[i],
                    ),
                ],
              ),
          ],
        );
      },
    );
  }
}
