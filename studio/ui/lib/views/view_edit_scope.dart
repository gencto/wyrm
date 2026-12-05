import 'package:material_ui/material_ui.dart';

import '../theme/extensions/colors.dart';
import '../theme/radii.dart';

/// One press picks one part: the deepest under the pointer. Every part
/// under it hears the same press, the deepest first; the rest are not
/// asked again for that pointer.
final class ViewPicker {
  ViewPicker(this.onPick);

  /// The id of the part picked.
  ValueChanged<String> onPick;
  int? _pointer;

  void pick(String id, PointerDownEvent event) {
    if (_pointer == event.pointer) {
      return;
    }
    _pointer = event.pointer;
    onPick(id);
  }
}

/// A surface in the builder (docs/design/specs/views-builder.md, phase 5):
/// its parts are picked by a press and the picked one is outlined; they do
/// not act.
class ViewEditScope extends InheritedWidget {
  const ViewEditScope({
    required this.picker,
    required this.picked,
    required super.child,
    super.key,
  });

  final ViewPicker picker;

  /// The id of the part picked; null: none.
  final String? picked;

  static ViewEditScope? maybeOf(BuildContext context) =>
      context.dependOnInheritedWidgetOfExactType<ViewEditScope>();

  @override
  bool updateShouldNotify(ViewEditScope old) => old.picked != picked;
}

/// A part of a surface: in the builder a press picks it, and the picked
/// one is outlined. Outside the builder it is its [child] and nothing
/// more.
class ViewPickable extends StatelessWidget {
  const ViewPickable({required this.id, required this.child, super.key});

  /// The id of the page's root part: a press on nothing else picks it.
  static const root = 'root';

  final String id;
  final Widget child;

  @override
  Widget build(BuildContext context) {
    final scope = ViewEditScope.maybeOf(context);
    if (scope == null) {
      return child;
    }
    final c = context.colors;
    return Listener(
      behavior: .translucent,
      onPointerDown: (e) => scope.picker.pick(id, e),
      child: DecoratedBox(
        position: .foreground,
        decoration: BoxDecoration(
          borderRadius: Radii.segment,
          border: Border.all(
            color: scope.picked == id ? c.ember : Colors.transparent,
            width: 2,
          ),
        ),
        child: child,
      ),
    );
  }
}
