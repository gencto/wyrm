import 'package:equatable/equatable.dart';
import 'package:material_ui/material_ui.dart';

import '../theme/extensions/colors.dart';
import '../theme/sizes.dart';
import 'view_style.dart';

/// The figure a `Shape` part draws (`kind` in a document).
enum ShapeKind {
  rect('rect'),
  ellipse('ellipse');

  const ShapeKind(this.wire);

  /// The name in a document.
  final String wire;

  /// The kind [name] names; [rect] for anything else.
  static ShapeKind fromWire(String? name) =>
      values.where((k) => k.wire == name).firstOrNull ?? rect;
}

/// What [ViewShape] draws: the figure, and the state a rule gave it.
final class ViewShapeVm extends Equatable {
  const ViewShapeVm({required this.kind, this.state});

  final ShapeKind kind;

  /// Null: no rule holds, the outline is plain.
  final ViewState? state;

  @override
  List<Object?> get props => [kind, state];
}

/// The `Shape` part of a view (docs/design/specs/genui-views.md §3.7): an
/// outline that fills the box it is given, a vessel, a room or a zone of a
/// mimic. A rule gives it a state: the outline takes the state's colour
/// and the figure a tint of it. Where no height is given it is
/// [AppSizes.viewShape] high.
class ViewShape extends StatelessWidget {
  const ViewShape({required this.vm, super.key});

  final ViewShapeVm vm;

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, room) {
      final c = context.colors;
      return CustomPaint(
        size: Size(
          room.hasBoundedWidth ? room.maxWidth : AppSizes.viewShape,
          room.hasBoundedHeight ? room.maxHeight : AppSizes.viewShape,
        ),
        painter: _ShapePainter(
          kind: vm.kind,
          color: vm.state?.of(c) ?? c.text3,
          tinted: vm.state != null && vm.state != .normal,
        ),
      );
    },
  );
}

class _ShapePainter extends CustomPainter {
  const _ShapePainter({
    required this.kind,
    required this.color,
    required this.tinted,
  });

  final ShapeKind kind;
  final Color color;
  final bool tinted;

  @override
  void paint(Canvas canvas, Size size) {
    final line = Paint()
      ..color = color
      ..style = .stroke
      ..strokeWidth = AppSizes.viewShapeLine;
    final tint = Paint()..color = color.withValues(alpha: 0.16);
    final box = (Offset.zero & size).deflate(AppSizes.viewShapeLine / 2);
    switch (kind) {
      case .rect:
        if (tinted) {
          canvas.drawRect(box, tint);
        }
        canvas.drawRect(box, line);
      case .ellipse:
        if (tinted) {
          canvas.drawOval(box, tint);
        }
        canvas.drawOval(box, line);
    }
  }

  @override
  bool shouldRepaint(_ShapePainter old) =>
      old.kind != kind || old.color != color || old.tinted != tinted;
}
