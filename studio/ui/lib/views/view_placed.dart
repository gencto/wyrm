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
    required this.near,
  });

  /// A canvas: the units of its sheet.
  static const canvas = ViewBoxGrid(
    step: 8,
    least: 8,
    corner: 10000,
    side: 10000,
    near: 6,
  );

  /// A stack: percent of its area.
  static const stack = ViewBoxGrid(
    step: 1,
    least: 1,
    corner: 99,
    side: 100,
    near: 0,
  );

  final int step;
  final int least;
  final int corner;
  final int side;

  /// How close a side comes to a side of another part before it goes to
  /// it and not to the step; 0: it goes to the step only (a guide still
  /// shows where it lies on a line of another part).
  final int near;

  int _snap(double v) => (v / step).round() * step;

  int cornerAt(double v) => _snap(v).clamp(0, corner);

  int sideAt(double v) => _snap(v).clamp(least, side);
}

/// Where one side of a dragged box goes ([at]), and the line of another
/// part it lies on ([guide]; null: on none).
final class _Aligned {
  const _Aligned(this.at, [this.guide]);

  final int at;
  final double? guide;
}

/// The box a drag in hand makes, and the guides it lies on: a line down
/// at [guideX], a line along at [guideY].
final class _Dragged {
  const _Dragged(this.box, [this.guideX, this.guideY]);

  final ViewBoxMove box;
  final double? guideX;
  final double? guideY;
}

/// The lines of the other parts along one axis that a dragged part is
/// aligned to: their two sides and their middle.
List<double> _linesOf(Iterable<ViewBox> others, {required bool across}) => [
  for (final o in others)
    if (o.w > 0 && o.h > 0)
      ...across
          ? [o.x, o.x + o.w / 2, o.x + o.w]
          : [o.y, o.y + o.h / 2, o.y + o.h],
];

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
    this.others = const [],
    this.sheet,
    super.key,
  });

  /// The id of the child; null: it is not dragged.
  final String? id;
  final ViewBox box;
  final ViewBoxGrid grid;

  /// One unit of the box in the holder's own pixels, along and down.
  final double unitX;
  final double unitY;

  /// The boxes of the other parts of the holder: a dragged side that
  /// comes near a side or the middle of one of them goes to it, and a
  /// guide is drawn there.
  final List<ViewBox> others;

  /// The holder's size in the box's units, for the length of a guide;
  /// null: no guide is drawn.
  final Size? sheet;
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

  /// A box moved to the corner [raw] along one axis, [length] long: the
  /// side or the middle of it that is nearest a line of another part goes
  /// to that line; with none near, the corner goes to the step. The guide
  /// is the line a side or the middle then lies on.
  _Aligned _corner(double raw, double length, List<double> lines) {
    final g = widget.grid;
    double? best;
    for (final line in lines) {
      for (final part in [0.0, length / 2, length]) {
        final by = line - (raw + part);
        if (by.abs() <= g.near && (best == null || by.abs() < best.abs())) {
          best = by;
        }
      }
    }
    final near = best == null ? null : (raw + best).round();
    final at = near != null && near >= 0 && near <= g.corner
        ? near
        : g.cornerAt(raw);
    return _Aligned(
      at,
      lines
          .where((l) => l == at || l == at + length / 2 || l == at + length)
          .firstOrNull,
    );
  }

  /// A box that starts at [corner] and is pulled to the far side [raw]:
  /// near a line of another part the side goes to it, else the length
  /// goes to the step. The guide is the line the side then lies on.
  _Aligned _side(int corner, double raw, List<double> lines) {
    final g = widget.grid;
    double? best;
    for (final line in lines) {
      final by = (line - raw).abs();
      if (by <= g.near && (best == null || by < (best - raw).abs())) {
        best = line;
      }
    }
    final near = best == null ? null : (best - corner).round();
    final length = near != null && near >= g.least && near <= g.side
        ? near
        : g.sideAt(raw - corner);
    return _Aligned(
      length,
      lines.where((l) => l == corner + length).firstOrNull,
    );
  }

  /// The box as the drag in hand makes it, and the guides it is aligned
  /// to (along, then down): only the sides the drag changes move, to a
  /// line of another part or to the step; the others stay as the document
  /// has them.
  _Dragged _aligned(String id) {
    final b = widget.box;
    final moved = _move != Offset.zero;
    final sized = _size != Offset.zero;
    if (_asked case final asked? when !moved && !sized) {
      return _Dragged(asked);
    }
    final across = _linesOf(widget.others, across: true);
    final down = _linesOf(widget.others, across: false);
    final x = moved
        ? _corner(b.x + _move.dx, b.w, across)
        : _Aligned(b.x.round());
    final y = moved
        ? _corner(b.y + _move.dy, b.h, down)
        : _Aligned(b.y.round());
    final w = sized
        ? _side(x.at, b.x + b.w + _size.dx, across)
        : _Aligned(b.w.round());
    final h = sized
        ? _side(y.at, b.y + b.h + _size.dy, down)
        : _Aligned(b.h.round());
    return _Dragged(
      ViewBoxMove(id: id, x: x.at, y: y.at, w: w.at, h: h.at),
      x.guide ?? w.guide,
      y.guide ?? h.guide,
    );
  }

  ViewBoxMove _now(String id) => _aligned(id).box;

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
    final dragged = _aligned(id);
    final now = dragged.box;
    final (guideX, guideY) = (dragged.guideX, dragged.guideY);
    final sheet = widget.sheet;
    return Positioned(
      left: (still ? b.x : now.x) * widget.unitX,
      top: (still ? b.y : now.y) * widget.unitY,
      width: (still ? b.w : now.w) * widget.unitX,
      height: (still ? b.h : now.h) * widget.unitY,
      child: Stack(
        fit: .expand,
        clipBehavior: .none,
        children: [
          if (sheet != null && (guideX != null || guideY != null))
            IgnorePointer(
              child: CustomPaint(
                key: ValueKey('guides-$id'),
                painter: _GuidePainter(
                  color: context.colors.ember,
                  // the guides in the box's own pixels
                  x: guideX == null ? null : (guideX - now.x) * widget.unitX,
                  y: guideY == null ? null : (guideY - now.y) * widget.unitY,
                  sheet: Rect.fromLTWH(
                    -now.x * widget.unitX,
                    -now.y * widget.unitY,
                    sheet.width * widget.unitX,
                    sheet.height * widget.unitY,
                  ),
                ),
              ),
            ),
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

/// The guides of a drag: a line down at [x] and a line along at [y], as
/// long as the holder ([sheet]), in the dragged box's own pixels.
class _GuidePainter extends CustomPainter {
  const _GuidePainter({
    required this.color,
    required this.x,
    required this.y,
    required this.sheet,
  });

  final Color color;
  final double? x;
  final double? y;
  final Rect sheet;

  @override
  void paint(Canvas canvas, Size size) {
    final line = Paint()
      ..color = color
      ..strokeWidth = AppSizes.viewEditorGuide;
    if (x case final x?) {
      canvas.drawLine(Offset(x, sheet.top), Offset(x, sheet.bottom), line);
    }
    if (y case final y?) {
      canvas.drawLine(Offset(sheet.left, y), Offset(sheet.right, y), line);
    }
  }

  @override
  bool shouldRepaint(_GuidePainter old) =>
      old.color != color || old.x != x || old.y != y || old.sheet != sheet;
}
