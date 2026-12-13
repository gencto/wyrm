// *Share views* (ADR 0057): the server runs while the setting is on and
// somebody is logged in, and says why it does not.
import 'dart:io';

import 'package:business/redux/services/viewer_share/viewer_share.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:models/view_share_fault.dart';

final class _Seen implements ViewerShareServiceListener {
  final all = <String>[];

  @override
  void onShare({int? port, ViewShareFault? fault}) =>
      all.add(fault?.name ?? (port == null ? 'off' : 'on'));
}

void main() {
  late Directory root;
  late _Seen seen;
  final gateway = Uri.parse('http://127.0.0.1:9');

  ViewerShareService service({Directory? webRoot, int port = 0}) =>
      ViewerShareService(
        listener: seen,
        project: (_, _) async => null,
        webRoot: webRoot,
        port: port,
      );

  Future<int> status(int port) async {
    final client = HttpClient();
    try {
      final req = await client.getUrl(
        Uri.parse('http://127.0.0.1:$port/viewer/x'),
      );
      final res = await req.close();
      await res.drain<void>();
      return res.statusCode;
    } finally {
      client.close(force: true);
    }
  }

  setUp(() {
    HttpOverrides.global = null;
    seen = _Seen();
    root = Directory.systemTemp.createTempSync('share');
    File('${root.path}/index.html').writeAsStringSync('<viewer>');
  });

  tearDown(() => root.deleteSync(recursive: true));

  test(
    'it serves only while the setting is on and somebody is logged in',
    () async {
      final probe = await ServerSocket.bind(InternetAddress.loopbackIPv4, 0);
      final port = probe.port;
      await probe.close();
      final s = service(webRoot: root, port: port);

      await s.setOn(on: true);
      expect(seen.all, ['off'], reason: 'nobody is logged in');

      await s.attach(gateway, HttpClient.new);
      expect(seen.all.last, 'on');
      expect(await status(port), 200);

      await s.detach();
      expect(seen.all.last, 'off');
      await expectLater(status(port), throwsA(isA<SocketException>()));

      await s.attach(gateway, HttpClient.new);
      expect(await status(port), 200);
      await s.setOn(on: false);
      expect(seen.all.last, 'off');
      await expectLater(status(port), throwsA(isA<SocketException>()));
      await s.dispose();
    },
  );

  test(
    'a log-in on another gateway starts the server again in front of it',
    () async {
      final s = service(webRoot: root);
      await s.setOn(on: true);
      await s.attach(gateway, HttpClient.new);
      await s.attach(Uri.parse('http://127.0.0.1:10'), HttpClient.new);
      expect(seen.all, ['off', 'on', 'on']);
      await s.dispose();
      expect(seen.all.last, 'off');
    },
  );

  test('it says why it does not serve', () async {
    final none = service();
    await none.setOn(on: true);
    await none.attach(gateway, HttpClient.new);
    expect(seen.all.last, ViewShareFault.noViewer.name);

    final empty = Directory.systemTemp.createTempSync('share-empty');
    addTearDown(() => empty.deleteSync(recursive: true));
    final unpacked = service(webRoot: empty);
    await unpacked.setOn(on: true);
    await unpacked.attach(gateway, HttpClient.new);
    expect(seen.all.last, ViewShareFault.noViewer.name);

    final taken = await ServerSocket.bind(InternetAddress.loopbackIPv4, 0);
    addTearDown(taken.close);
    final busy = service(webRoot: root, port: taken.port);
    await busy.setOn(on: true);
    await busy.attach(gateway, HttpClient.new);
    expect(seen.all.last, ViewShareFault.portBusy.name);
    // The port free again: the next change starts it.
    await taken.close();
    await busy.attach(gateway, HttpClient.new);
    expect(seen.all.last, 'on');
    await busy.dispose();
  });
}
