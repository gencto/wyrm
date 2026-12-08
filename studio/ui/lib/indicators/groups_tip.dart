import 'package:material_ui/material_ui.dart';

/// [child] with [tip] as its tooltip, or [child] alone when [tip] is null.
Widget withGroupsTip(String? tip, Widget child) => switch (tip) {
  final t? => Tooltip(
    message: t,
    waitDuration: const Duration(milliseconds: 600),
    child: child,
  ),
  null => child,
};
