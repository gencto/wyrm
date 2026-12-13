import 'dart:math' as math;

import 'package:equatable/equatable.dart';
import 'package:material_ui/material_ui.dart';

import '../theme/extensions/colors.dart';
import '../theme/typography.dart';
import 'view_style.dart';

/// The equipment a `Symbol` part draws (`kind` in a document).
enum SymbolKind {
  /// ISO 14617: a circle with a triangle that points downstream.
  pump('pump'),

  /// A vessel, filled from its bottom to its level.
  tank('tank'),

  /// Two triangles that meet at their points; filled while open.
  valve('valve'),

  /// A circle with the letter M.
  motor('motor'),

  /// A circle with three blades.
  fan('fan'),

  /// Any other kind: a plain circle.
  plain('');

  const SymbolKind(this.wire);

  /// The name in a document.
  final String wire;

  /// The kind [name] names; [plain] for anything else.
  static SymbolKind fromWire(String? name) =>
      values.where((k) => k != plain && k.wire == name).firstOrNull ?? plain;
}

/// What [ViewSymbol] draws: the kind of equipment, its state, and one
/// figure beside it.
final class ViewSymbolVm extends Equatable {
  const ViewSymbolVm({
    required this.kind,
    required this.state,
    required this.word,
    this.value = '',
    this.unit = '',
    this.size = ViewSize.m,
    this.level,
  });

  final SymbolKind kind;
  final ViewState state;

  /// `running`, `stopped`, `fault`, `no data`.
  final String word;
  final String value;
  final String unit;
  final ViewSize size;

  /// How full a tank is, 0 to 1; null: not known, nothing is filled.
  final double? level;

  @override
  List<Object?> get props => [kind, state, word, value, unit, size, level];
}

/// The `Symbol` part of a view: a process symbol whose colour is its state
/// (running `good`, fault `bad`, stopped `muted`) with the state in words
/// beside it. A tank also shows its level.
class ViewSymbol extends StatelessWidget {
  const ViewSymbol({required this.vm, super.key});

  final ViewSymbolVm vm;

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, room) {
      final c = context.colors;
      final d = ViewScope.densityOf(context);
      final color = vm.state.of(c);
      final words = vm.word.isNotEmpty || vm.value.isNotEmpty;
      // In a box of a canvas or of a stack the drawing takes the box: all
      // of it without words, half of its width beside them. Elsewhere its
      // size follows the density.
      final side = room.hasTightWidth && room.hasTightHeight
          ? math.min(
              room.maxHeight,
              words ? room.maxWidth / 2 : room.maxWidth,
            )
          : d.value * 1.8 * vm.size.scale;
      final drawing = CustomPaint(
        size: Size.square(side),
        painter: _SymbolPainter(
          kind: vm.kind,
          color: color,
          filled: vm.state == .on || vm.state == .alarm,
          level: vm.level,
        ),
      );
      if (!words) {
        return Center(child: drawing);
      }
      return Row(
        mainAxisSize: .min,
        spacing: 12,
        children: [
          drawing,
          Flexible(
            child: Column(
              crossAxisAlignment: .start,
              mainAxisSize: .min,
              children: [
                if (vm.word.isNotEmpty)
                  Text(
                    vm.word,
                    style: boardText(
                      size: d.type.label,
                      weight: .w500,
                      color: color,
                    ),
                  ),
                if (vm.value.isNotEmpty)
                  Text(
                    vm.unit.isEmpty ? vm.value : '${vm.value} ${vm.unit}',
                    style: boardText(
                      size: d.type.label,
                      color: c.text3,
                      code: true,
                    ),
                  ),
              ],
            ),
          ),
        ],
      );
    },
  );
}

class _SymbolPainter extends CustomPainter {
  const _SymbolPainter({
    required this.kind,
    required this.color,
    required this.filled,
    required this.level,
  });

  final SymbolKind kind;
  final Color color;
  final bool filled;
  final double? level;

  @override
  void paint(Canvas canvas, Size size) {
    final line = Paint()
      ..color = color
      ..style = .stroke
      ..strokeJoin = .round
      ..strokeWidth = size.width / 16;
    final fill = Paint()..color = color;
    final center = size.center(.zero);
    final r = size.width / 2 - line.strokeWidth;
    switch (kind) {
      case .pump:
        canvas.drawCircle(center, r, line);
        // ISO 14617 pump: a circle with a triangle that points downstream.
        final tri = Path()
          ..moveTo(center.dx - r * 0.5, center.dy - r * 0.62)
          ..lineTo(center.dx + r * 0.78, center.dy)
          ..lineTo(center.dx - r * 0.5, center.dy + r * 0.62)
          ..close();
        canvas.drawPath(tri, filled ? fill : line);
      case .tank:
        final body = RRect.fromRectAndRadius(
          Rect.fromCenter(center: center, width: r * 1.5, height: r * 2),
          Radius.circular(r * 0.3),
        );
        if (level case final l?) {
          final full = l.clamp(0.0, 1.0);
          canvas
            ..save()
            ..clipRRect(body)
            ..drawRect(
              Rect.fromLTRB(
                body.left,
                body.bottom - body.height * full,
                body.right,
                body.bottom,
              ),
              Paint()..color = color.withValues(alpha: 0.35),
            )
            ..restore();
        }
        canvas.drawRRect(body, line);
      case .valve:
        // Two triangles that meet at their points, the flow through them.
        final (w, h) = (r, r * 0.62);
        final bow = Path()
          ..moveTo(center.dx - w, center.dy - h)
          ..lineTo(center.dx, center.dy)
          ..lineTo(center.dx - w, center.dy + h)
          ..close()
          ..moveTo(center.dx + w, center.dy - h)
          ..lineTo(center.dx, center.dy)
          ..lineTo(center.dx + w, center.dy + h)
          ..close();
        canvas.drawPath(bow, filled ? fill : line);
      case .motor:
        canvas.drawCircle(center, r, line);
        // the letter M, drawn: a painter has no type size of the theme
        final (w, h) = (r * 0.42, r * 0.45);
        final m = Path()
          ..moveTo(center.dx - w, center.dy + h)
          ..lineTo(center.dx - w, center.dy - h)
          ..lineTo(center.dx, center.dy + h * 0.3)
          ..lineTo(center.dx + w, center.dy - h)
          ..lineTo(center.dx + w, center.dy + h);
        canvas.drawPath(m, line);
      case .fan:
        canvas.drawCircle(center, r, line);
        for (var blade = 0; blade < 3; blade++) {
          canvas
            ..save()
            ..translate(center.dx, center.dy)
            ..rotate(blade * 2 * math.pi / 3)
            ..drawOval(
              Rect.fromLTWH(r * 0.08, -r * 0.2, r * 0.8, r * 0.4),
              filled ? fill : line,
            )
            ..restore();
        }
      case .plain:
        canvas.drawCircle(center, r, line);
    }
  }

  @override
  bool shouldRepaint(_SymbolPainter old) =>
      old.kind != kind ||
      old.color != color ||
      old.filled != filled ||
      old.level != level;
}
