import 'package:equatable/equatable.dart';
import 'package:material_ui/material_ui.dart';

import '../theme/extensions/colors.dart';
import '../theme/sizes.dart';
import 'view_style.dart';

/// The way a `Pipe` part runs through its box (`route` in a document):
/// straight, or a bend that joins the middles of two sides.
enum PipeRoute {
  /// Left to right.
  across('h'),

  /// Top to bottom.
  down('v'),

  /// The top side to the right side.
  topRight('ne'),

  /// The top side to the left side.
  topLeft('nw'),

  /// The bottom side to the right side.
  bottomRight('se'),

  /// The bottom side to the left side.
  bottomLeft('sw');

  const PipeRoute(this.wire);

  /// The name in a document.
  final String wire;

  /// The route [name] names; null for anything else.
  static PipeRoute? fromWire(String? name) =>
      values.where((r) => r.wire == name).firstOrNull;
}

/// What [ViewPipe] draws: the route, and the state of what flows.
final class ViewPipeVm extends Equatable {
  const ViewPipeVm({this.route, this.state});

  /// Null: along the longer side of the box.
  final PipeRoute? route;

  /// Null: nothing says whether it flows, the line is plain.
  final ViewState? state;

  @override
  List<Object?> get props => [route, state];
}

/// The `Pipe` part of a view (docs/design/specs/genui-views.md §3.7): a
/// line through the box it is given, coloured by its state (flowing
/// `good`, not flowing `muted`). Where no height is given it is
/// [AppSizes.viewPipeRoom] high.
class ViewPipe extends StatelessWidget {
  const ViewPipe({required this.vm, super.key});

  final ViewPipeVm vm;

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, room) {
      final c = context.colors;
      return CustomPaint(
        size: Size(
          room.hasBoundedWidth ? room.maxWidth : AppSizes.viewShape,
          room.hasBoundedHeight ? room.maxHeight : AppSizes.viewPipeRoom,
        ),
        painter: _PipePainter(
          route: vm.route,
          color: vm.state?.of(c) ?? c.text3,
        ),
      );
    },
  );
}

class _PipePainter extends CustomPainter {
  const _PipePainter({required this.route, required this.color});

  final PipeRoute? route;
  final Color color;

  @override
  void paint(Canvas canvas, Size size) {
    final line = Paint()
      ..color = color
      ..style = .stroke
      ..strokeJoin = .round
      ..strokeWidth = AppSizes.viewPipe;
    final (w, h) = (size.width, size.height);
    final mid = size.center(.zero);
    final (top, bottom) = (Offset(mid.dx, 0), Offset(mid.dx, h));
    final (left, right) = (Offset(0, mid.dy), Offset(w, mid.dy));
    final points = switch (route ?? (w >= h ? .across : .down)) {
      .across => [left, right],
      .down => [top, bottom],
      .topRight => [top, mid, right],
      .topLeft => [top, mid, left],
      .bottomRight => [bottom, mid, right],
      .bottomLeft => [bottom, mid, left],
    };
    final path = Path()..moveTo(points.first.dx, points.first.dy);
    for (final p in points.skip(1)) {
      path.lineTo(p.dx, p.dy);
    }
    canvas.drawPath(path, line);
  }

  @override
  bool shouldRepaint(_PipePainter old) =>
      old.route != route || old.color != color;
}
