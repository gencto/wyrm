import 'package:flutter_test/flutter_test.dart';

/// Lets real time pass (the fake broker's answers, a file on the disk) and
/// the screen follow it, in [rounds] of [real] and of [frame] on the test's
/// own clock.
///
/// Real time is short for what a loaded machine writes to a disk: a test
/// that needs such a thing done names it, [until]. The rounds then go on
/// until it holds, and the test fails with [until]'s reason when it does not
/// within [bound] of real time.
Future<void> settled(
  WidgetTester tester, {
  int rounds = 6,
  Duration real = const Duration(milliseconds: 10),
  Duration frame = const Duration(milliseconds: 100),
  Until? until,
  Duration bound = const Duration(seconds: 30),
}) async {
  Future<void> round() async {
    await tester.runAsync(() => Future<void>.delayed(real));
    await tester.pump(frame);
  }

  for (var i = 0; i < rounds; i++) {
    await round();
  }
  if (until == null) {
    return;
  }
  final waited = Stopwatch()..start();
  while (!until.holds()) {
    if (waited.elapsed > bound) {
      fail('${until.what}: not within ${bound.inSeconds} s');
    }
    await round();
  }
  // what the last of it showed is drawn
  await tester.pump(frame);
}

/// What a test waits for, and how it is called when it does not come.
class Until {
  const Until(this.what, this.holds);

  final String what;
  final bool Function() holds;
}
