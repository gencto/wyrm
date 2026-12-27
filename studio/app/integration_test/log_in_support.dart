// What the integration tests share of the log-in page
// (docs/design/specs/login.md §3).
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';

/// Picks the broker at [gateway] by its address and goes on to its user and
/// password: `Change` while the page stands at a broker used before, and
/// `Another way to log in` where this computer keeps a device key.
///
/// The form's fields are the user, then the password.
Future<Finder> pickBroker(WidgetTester tester, String gateway) async {
  await typeBroker(tester, gateway);
  final another = find.text('Another way to log in');
  if (another.evaluate().isNotEmpty) {
    await tester.tap(another);
    await _wait(tester);
  }
  return find.byType(EditableText);
}

/// Types [gateway] as the broker's address and presses `Next`.
Future<void> typeBroker(WidgetTester tester, String gateway) async {
  final change = find.text('Change');
  if (change.evaluate().isNotEmpty) {
    await tester.tap(change);
    await _wait(tester);
  }
  // under the brokers found and the range to probe
  final address = find.byType(EditableText).last;
  await tester.ensureVisible(address);
  await tester.enterText(address, gateway);
  await tester.tap(find.text('Next'));
  await _wait(tester, 3000);
}

Future<void> _wait(WidgetTester tester, [int ms = 1500]) async {
  for (var i = 0; i < ms ~/ 100; i++) {
    await tester.pump(const Duration(milliseconds: 100));
  }
}
