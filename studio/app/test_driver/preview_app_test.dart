// Drives test_driver/preview_app.dart against the demo's plant broker:
//
//   (examples/demo plant running)
//   cd studio/app && flutter drive -d macos \
//     --target=test_driver/preview_app.dart \
//     --driver=test_driver/preview_app_test.dart
//
// WYRM_GATEWAY in the environment names another gateway (the driver runs
// on the Dart VM: a `--dart-define` reaches the app, not this script).
//
// The preview is another engine: the driver cannot read its widgets. Each
// step prints `STAGE <name>` and holds still a few seconds, so a screen
// capture taken then (screencapture) shows the windows.
import 'dart:io';

import 'package:flutter_driver/flutter_driver.dart';
import 'package:test/test.dart';

final String gateway =
    Platform.environment['WYRM_GATEWAY'] ?? 'http://127.0.0.1:8446';

void main() {
  late FlutterDriver driver;

  setUpAll(() async => driver = await FlutterDriver.connect());
  tearDownAll(() => driver.close());

  Future<String> step(String name, [int holdS = 0]) async {
    final answer = await driver.requestData(
      name,
      timeout: const Duration(seconds: 60),
    );
    // ignore: avoid_print, the driver's output is read by the person.
    print('STAGE ${name.split(' ').first}: $answer');
    await Future<void>.delayed(Duration(seconds: holdS));
    return answer;
  }

  test('a kept project in its preview window', () async {
    await Future<void>.delayed(const Duration(seconds: 3));
    expect(await step('login $gateway', 2), 'token true');
    expect(await step('keep'), startsWith('kept demo-plant'));
    expect(await step('open', 10), 'opened demo-plant');
    await step('state');
    expect(await step('open', 3), 'opened demo-plant');
    expect(await step('edit', 6), 'edited');
    // By default the window does not take the focus; kept in focus it is
    // on top and active, and opens so again.
    expect(await step('focus on', 4), 'focus on');
    await step('state');
    expect(await step('close', 2), 'closed');
    expect(await step('open', 5), 'opened demo-plant');
    await step('state');
    expect(await step('focus off', 2), 'focus off');
    await step('state');
    expect(await step('close', 3), 'closed');
    // The tray's menu names the kept project: a right click on the icon
    // in this pause shows it (cliclick, screencapture).
    expect(await step('tray', 25), contains('demo-plant'));
  }, timeout: const Timeout(Duration(minutes: 4)));
}
