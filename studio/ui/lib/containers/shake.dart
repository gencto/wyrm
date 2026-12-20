import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../theme/motion.dart';

/// Shakes its child sideways once each time [trigger] changes to a new
/// non-null value (docs/design/specs/login.md §4.7, a wrong password):
/// 0.45 s through the board's `wy-shake` keyframes, x 0 → −1 (10 %) → 2 →
/// −4 → 4 → −4 → 4 → −4 → 2 → −1 (90 %) → 0. The board names no timing
/// function, so each segment eases with CSS `ease`. Under reduced motion it
/// stays still.
class Shake extends StatefulWidget {
  const Shake({required this.child, this.trigger, super.key});

  final Widget child;

  /// A new value shakes; null and the same value do not.
  final Object? trigger;

  @override
  State<Shake> createState() => _ShakeState();
}

class _ShakeState extends State<Shake> with SingleTickerProviderStateMixin {
  late final _shake = AnimationController(vsync: this, duration: Motion.shake);

  static const _frames = <Keyframe>[
    Keyframe(0, 0),
    Keyframe(.1, -1),
    Keyframe(.2, 2),
    Keyframe(.3, -4),
    Keyframe(.4, 4),
    Keyframe(.5, -4),
    Keyframe(.6, 4),
    Keyframe(.7, -4),
    Keyframe(.8, 2),
    Keyframe(.9, -1),
    Keyframe(1, 0),
  ];

  @override
  void initState() {
    super.initState();
    if (widget.trigger != null) {
      WidgetsBinding.instance.addPostFrameCallback((_) => _start());
    }
  }

  @override
  void didUpdateWidget(Shake old) {
    super.didUpdateWidget(old);
    if (widget.trigger != null && widget.trigger != old.trigger) {
      _start();
    }
  }

  void _start() {
    if (mounted && !reduceMotion(context)) {
      _shake.forward(from: 0).ignore();
    }
  }

  @override
  void dispose() {
    _shake.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => AnimatedBuilder(
    animation: _shake,
    builder: (context, child) => Transform.translate(
      offset: Offset(
        _shake.isAnimating ? keyframes(_shake.value, _frames, Curves.ease) : 0,
        0,
      ),
      child: child,
    ),
    child: widget.child,
  );
}
