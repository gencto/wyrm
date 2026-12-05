import 'package:material_ui/material_ui.dart';

import '../theme/extensions/colors.dart';
import '../theme/sizes.dart';
import 'catalog/part_data.dart' show ViewBox;
import 'view_edit_scope.dart';

/// The numbers a box is dragged by in the builder: the step it snaps to,
/// its smallest side, and how far a corner and a side may go, in the
/// units of the part that holds it.
final class ViewBoxGrid {
  const ViewBoxGrid({
    required this.step,
    required this.least,
    required this.corner,
    required this.side,
  });

  /// A canvas: the units of its sheet.
  static const canvas = ViewBoxGrid(
    step: 8,
    least: 8,
    corner: 10000,
    side: 10000,
  );

  /// A stack: percent of its area.
  static const stack = ViewBoxGrid(step: 1, least: 1, corner: 99, side: 100);

  final int step;
  final int least;
  final int corner;
  final int side;

  int _snap(double v) => (v / step).round() * step;

  int cornerAt(double v) => _snap(v).clamp(0, corner);

  int sideAt(double v) => _snap(v).clamp(least, side);
}

/// A child of a canvas or of a stack where its [box] says
/// (docs/design/specs/genui-views.md §3.5, §3.6). In the builder it is
/// dragged to another place, and the picked one has a handle in its
/// corner that changes its size; the new box is told when the pointer
/// leaves it (docs/design/specs/views-builder.md, phase 9).
class ViewPlaced extends StatefulWidget {
  const ViewPlaced({
    required this.box,
    required this.child,
    required this.grid,
    this.id,
    this.unitX = 1,
    this.unitY = 1,
    super.key,
  });

  /// The id of the child; null: it is not dragged.
  final String? id;
  final ViewBox box;
  final ViewBoxGrid grid;

  /// One unit of the box in the holder's own pixels, along and down.
  final double unitX;
  final double unitY;
  final Widget child;

  @override
  State<ViewPlaced> createState() => _ViewPlacedState();
}

class _ViewPlacedState extends State<ViewPlaced> {
  /// What the drag in hand adds to the box, in its units.
  Offset _move = Offset.zero;
  Offset _size = Offset.zero;

  /// The box asked for and not shown by the document yet.
  ViewBoxMove? _asked;

  @override
  void didUpdateWidget(ViewPlaced old) {
    super.didUpdateWidget(old);
    final (a, b) = (old.box, widget.box);
    if (a.x != b.x || a.y != b.y || a.w != b.w || a.h != b.h) {
      _asked = null;
    }
  }

  /// The box as the drag in hand makes it: only the sides the drag
  /// changes go to the step, the others stay as the document has them.
  ViewBoxMove _now(String id) {
    final (g, b) = (widget.grid, widget.box);
    final moved = _move != Offset.zero;
    final sized = _size != Offset.zero;
    return switch (_asked) {
      final asked? when !moved && !sized => asked,
      _ => ViewBoxMove(
        id: id,
        x: moved ? g.cornerAt(b.x + _move.dx) : b.x.round(),
        y: moved ? g.cornerAt(b.y + _move.dy) : b.y.round(),
        w: sized ? g.sideAt(b.w + _size.dx) : b.w.round(),
        h: sized ? g.sideAt(b.h + _size.dy) : b.h.round(),
      ),
    };
  }

  Offset _units(Offset pixels) => Offset(
    widget.unitX > 0 ? pixels.dx / widget.unitX : 0,
    widget.unitY > 0 ? pixels.dy / widget.unitY : 0,
  );

  void _end(String id, ValueChanged<ViewBoxMove> onBox) {
    final to = _now(id);
    final b = widget.box;
    final same =
        to.x == b.x.round() &&
        to.y == b.y.round() &&
        to.w == b.w.round() &&
        to.h == b.h.round();
    setState(() {
      _move = Offset.zero;
      _size = Offset.zero;
      _asked = same ? null : to;
    });
    if (!same) {
      onBox(to);
    }
  }

  void _cancel() => setState(() {
    _move = Offset.zero;
    _size = Offset.zero;
  });

  @override
  Widget build(BuildContext context) {
    final scope = ViewEditScope.maybeOf(context);
    final (id, onBox) = (widget.id, scope?.onBox);
    final b = widget.box;
    if (scope == null || id == null || onBox == null) {
      return Positioned(
        left: b.x * widget.unitX,
        top: b.y * widget.unitY,
        width: b.w * widget.unitX,
        height: b.h * widget.unitY,
        child: widget.child,
      );
    }
    final still =
        _asked == null && _move == Offset.zero && _size == Offset.zero;
    final now = _now(id);
    return Positioned(
      left: (still ? b.x : now.x) * widget.unitX,
      top: (still ? b.y : now.y) * widget.unitY,
      width: (still ? b.w : now.w) * widget.unitX,
      height: (still ? b.h : now.h) * widget.unitY,
      child: Stack(
        fit: .expand,
        children: [
          GestureDetector(
            key: ValueKey('drag-$id'),
            behavior: .translucent,
            dragStartBehavior: .down,
            onPanUpdate: (d) => setState(() => _move += _units(d.delta)),
            onPanEnd: (_) => _end(id, onBox),
            onPanCancel: _cancel,
            child: widget.child,
          ),
          if (scope.picked == id)
            Align(
              alignment: .bottomRight,
              child: MouseRegion(
                cursor: SystemMouseCursors.resizeDownRight,
                child: GestureDetector(
                  key: ValueKey('size-$id'),
                  dragStartBehavior: .down,
                  onPanUpdate: (d) => setState(() => _size += _units(d.delta)),
                  onPanEnd: (_) => _end(id, onBox),
                  onPanCancel: _cancel,
                  child: SizedBox.square(
                    dimension: AppSizes.viewEditorHandle,
                    child: ColoredBox(color: context.colors.ember),
                  ),
                ),
              ),
            ),
        ],
      ),
    );
  }
}
