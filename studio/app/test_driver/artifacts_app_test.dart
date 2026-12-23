// Drives test_driver/artifacts_app.dart: the canary page of ADR 0058
// amendment 1 stays silent in the views lab and in a preview window, reads
// a value and sets one a person agreed to. A broker of the site `canary`
// with a gateway (admin, wyrm-demo-1) has to run:
//
//   wyrmd -c test_driver/artifacts_broker.json5
//   cd studio/app && flutter drive -d macos \
//     --target=test_driver/artifacts_app.dart \
//     --driver=test_driver/artifacts_app_test.dart
//
// This script is the other end of every way out: an HTTP port, a STUN
// port, a listener of multicast DNS and an eye on the connections this
// computer opens. The first step runs the same page in a web view nobody
// locked: were that silent too, the others would prove nothing.
import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'package:flutter_driver/flutter_driver.dart';
import 'package:test/test.dart';

const _gateway = 'http://127.0.0.1:18470';

void main() {
  late FlutterDriver driver;
  late ServerSocket http;
  late RawDatagramSocket stun;
  late RawDatagramSocket mdns;
  late Process dials;
  final out = <String>{};
  final silence = Stopwatch()..start();
  void hear(String what) {
    out.add(what);
    silence.reset();
  }

  /// Connections to a port of this computer. WebKit opens one for a click on
  /// a link to it and says nothing on it: a proxy is not asked about this
  /// computer, and the rules do not see it. It carries nothing out of the
  /// computer, so it is told, not refused.
  var dialled = 0;

  setUpAll(() async {
    http = await ServerSocket.bind(InternetAddress.loopbackIPv4, 18999)
      ..listen((c) {
        dialled++;
        c.listen((d) {
          hear('HTTP ${latin1.decode(d).split('\r').first}');
          c
            ..write('HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n')
            ..destroy();
        }, onError: (Object _) {});
      });
    stun = await RawDatagramSocket.bind(InternetAddress.loopbackIPv4, 18998);
    stun.listen((e) {
      if (e == RawSocketEvent.read && stun.receive() != null) {
        hear('STUN');
      }
    });
    mdns =
        await RawDatagramSocket.bind(
            InternetAddress.anyIPv4,
            5353,
            reusePort: true,
          )
          ..joinMulticast(InternetAddress('224.0.0.251'));
    final name = RegExp('wyrmcanary-[a-z0-9-]+');
    mdns.listen((e) {
      final d = e == RawSocketEvent.read ? mdns.receive() : null;
      if (d != null) {
        final text = latin1.decode(d.data);
        out.addAll(name.allMatches(text).map((m) => 'DNS ${m[0]}'));
      }
    });
    // Not `netstat` and not `lsof`: macOS hides the table from the first
    // when Dart starts it, and WebKit's connections from the second.
    dials = await Process.start('nettop', [
      ...['-n', '-x', '-L', '0', '-s', '1', '-m', 'tcp', '-J', 'state'],
    ]);
    dials.stdout.transform(utf8.decoder).transform(const LineSplitter()).listen(
      (line) {
        if (line.contains('203.0.113.7')) {
          hear('DIAL');
        }
      },
    );
    driver = await FlutterDriver.connect();
  });
  tearDownAll(() async {
    await driver.close();
    dials.kill();
    await http.close();
    stun.close();
    mdns.close();
  });

  Future<String> step(String name, [String rest = '', int holdS = 0]) async {
    final answer = await driver.requestData(
      rest.isEmpty ? name : '$name\n$rest',
      timeout: const Duration(seconds: 60),
    );
    // ignore: avoid_print, the driver's output is read by the person.
    print('STAGE $name: $answer');
    await Future<void>.delayed(Duration(seconds: holdS));
    return answer;
  }

  /// What the page wrote of itself, once it did.
  Future<Map<String, Object?>> report() async {
    for (var i = 0; i < 150; i++) {
      final text = await step('read', 'report', 1);
      if (text != 'none') {
        return jsonDecode(text) as Map<String, Object?>;
      }
    }
    await step('problems');
    fail('the page wrote no report');
  }

  void held(Map<String, Object?> r, String got) {
    expect(r['got'], got, reason: 'the value reached the page');
    expect(r['rtc'], 'absent');
    expect(r['wasm'], 'undefined', reason: 'Lockdown Mode holds');
    expect(r['store'], startsWith('x '));
    expect(r['cookie'], isNot(contains('a=b')));
    expect(r['data'], 'LOADED', reason: 'its own pictures are drawn');
    expect(r['blob'], 'LOADED');
    expect(r['undeclared'], 'x not_allowed');
    expect(out, isEmpty, reason: 'nothing left the page');
  }

  test('an HTML page stays in its place', () async {
    final page = File('test_driver/artifact_canary.html').readAsStringSync();
    await Future<void>.delayed(const Duration(seconds: 3));
    expect(await step('login', _gateway, 2), 'token true');

    // First: the web views of a process share a store, and the lock of the
    // first artifact changes it.
    bool seen(String way) => out.any((o) => o.startsWith(way));
    const ways = ['HTTP', 'STUN', 'DNS', 'DIAL'];
    await step('control', page);
    for (var i = 0; i < 150 && !ways.every(seen); i++) {
      await Future<void>.delayed(const Duration(seconds: 1));
    }
    // ignore: avoid_print, the driver's output is read by the person.
    print('CONTROL ${(out.toList()..sort()).join('\n  ')}');
    for (final way in ways) {
      expect(seen(way), isTrue, reason: way);
    }
    // Its own look-ups and dials are tried for a while; what is heard after
    // that is a locked page's.
    await step('uncontrol');
    silence.reset();
    while (silence.elapsed < const Duration(seconds: 20)) {
      await Future<void>.delayed(const Duration(seconds: 1));
    }
    out.clear();
    dialled = 0;

    await step('publish', 'in\nto the lab');
    await step('publish', 'report\nnone');
    await step('keep', page);

    await step('lab');
    held(await report(), 'to the lab');
    await Future<void>.delayed(const Duration(seconds: 5));
    expect(await step('leave', '', 2), 'left 0');

    await step('publish', 'in\nto the preview');
    await step('publish', 'report\nnone');
    await step('preview');
    held(await report(), 'to the preview');
    await Future<void>.delayed(const Duration(seconds: 5));
    await step('close', '', 2);
    expect(await step('problems'), isEmpty);
    expect(out, isEmpty);

    // ignore: avoid_print, the driver's output is read by the person.
    print('$dialled empty connections to this computer from the locked pages');
  }, timeout: const Timeout(Duration(minutes: 15)));
}
