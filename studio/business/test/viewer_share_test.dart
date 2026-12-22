// *Share views* (ADR 0057): the server runs while the setting is on and
// somebody is logged in, and says why it does not.
import 'dart:io';

import 'package:business/redux/services/viewer_share/viewer_share.dart';
import 'package:business/wyrm/views/viewer_handoff.dart';
import 'package:business/wyrm/views/viewer_tls.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:models/view_share_fault.dart';
import 'package:wyrm_client/wyrm_client.dart' show GatewaySession;

final class _Seen implements ViewerShareServiceListener {
  final all = <String>[];

  @override
  void onShare({
    int? port,
    ViewShareFault? fault,
    String? host,
    String? fingerprint,
  }) {
    this.host = host;
    this.fingerprint = fingerprint;
    all.add(fault?.name ?? (port == null ? 'off' : 'on'));
  }

  String? host;
  String? fingerprint;
}

void main() {
  late Directory root;
  late _Seen seen;
  final gateway = Uri.parse('http://127.0.0.1:9');

  ViewerShareService service({
    Directory? webRoot,
    int port = 0,
    String? tlsDirectory,
    DateTime Function()? clock,
  }) => ViewerShareService(
    clock: clock ?? DateTime.now,
    listener: seen,
    project: (_, _) async => null,
    webRoot: webRoot,
    port: port,
    tlsDirectory: tlsDirectory,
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

  test('another port: the server moves there at once', () async {
    final probe = await ServerSocket.bind(InternetAddress.loopbackIPv4, 0);
    final port = probe.port;
    await probe.close();
    final taken = await ServerSocket.bind(InternetAddress.loopbackIPv4, 0);
    addTearDown(taken.close);
    final s = service(webRoot: root, port: taken.port);
    addTearDown(s.dispose);
    await s.setOn(on: true);
    await s.attach(gateway, HttpClient.new);
    expect(seen.all.last, ViewShareFault.portBusy.name);

    await s.setPort(port);
    expect(seen.all.last, 'on');
    expect(await status(port), 200);
    final told = seen.all.length;
    await s.setPort(port);
    expect(seen.all, hasLength(told), reason: 'the same port: nothing to do');
  });

  test('Studio locked: a link nobody used opens nothing, the views stay '
      'shared', () async {
    const held = GatewaySession(session: 's-1', exp: 1800000000);
    final s = service(webRoot: root);
    addTearDown(s.dispose);
    await s.setOn(on: true);
    await s.attach(gateway, HttpClient.new);
    final link = s.openLink('a', held)!;
    final page = File.fromUri(s.openPage('a', held)!);

    s.dropLinks();
    expect(await fetchHandoff(link, handoffCodeOf(link)!), isNull);
    expect(page.existsSync(), isFalse);
    expect(await status(link.port), 200);
  });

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

  test('open to the network it serves over HTTPS with the certificate it '
      'keeps, and plain HTTP no longer answers', () async {
    final probe = await ServerSocket.bind(InternetAddress.loopbackIPv4, 0);
    final port = probe.port;
    await probe.close();
    final keep = Directory.systemTemp.createTempSync('share-tls');
    addTearDown(() => keep.deleteSync(recursive: true));
    final s = service(webRoot: root, port: port, tlsDirectory: keep.path);
    addTearDown(s.dispose);

    await s.setOn(on: true);
    await s.attach(gateway, HttpClient.new);
    expect(seen.fingerprint, isNull, reason: 'this computer only');
    expect(await status(port), 200);

    await s.setNetwork(on: true);
    expect(seen.all.last, 'on');
    final print = seen.fingerprint;
    expect(print, isNotNull);
    expect(seen.host, isNotEmpty);
    expect(File('${keep.path}/viewer-tls/viewer.key').existsSync(), isTrue);

    // The password would cross it in the clear: no plain listener is left.
    await expectLater(status(port), throwsA(anything));

    String? shown;
    final client = HttpClient()
      ..badCertificateCallback = (cert, _, _) {
        shown = ViewerCertificate(certPem: cert.pem, keyPem: '').fingerprint;
        return true;
      };
    addTearDown(() => client.close(force: true));
    final req = await client.getUrl(
      Uri.parse('https://127.0.0.1:$port/viewer/x'),
    );
    final res = await req.close();
    await res.drain<void>();
    expect(res.statusCode, 200);
    expect(shown, print);

    // Back to this computer: the same certificate the next time.
    await s.setNetwork(on: false);
    expect(seen.fingerprint, isNull);
    expect(await status(port), 200);
    await s.setNetwork(on: true);
    expect(seen.fingerprint, print);
  });

  test('a certificate near its end is made again while it serves, and '
      'the new fingerprint is told', () async {
    final probe = await ServerSocket.bind(InternetAddress.loopbackIPv4, 0);
    final port = probe.port;
    await probe.close();
    final keep = Directory.systemTemp.createTempSync('share-renew');
    addTearDown(() => keep.deleteSync(recursive: true));
    var now = DateTime.now();
    final s = service(
      webRoot: root,
      port: port,
      tlsDirectory: keep.path,
      clock: () => now,
    );
    addTearDown(s.dispose);

    await s.setOn(on: true);
    await s.setNetwork(on: true);
    await s.attach(gateway, HttpClient.new);
    final first = seen.fingerprint;
    expect(first, isNotNull);

    await s.renewIfDue();
    expect(seen.fingerprint, first, reason: 'nothing is due');
    final told = seen.all.length;

    now = now.add(const Duration(days: viewerCertificateDays - 10));
    await s.renewIfDue();
    expect(seen.fingerprint, isNot(first));
    expect(seen.all.length, greaterThan(told));
    expect(seen.all.last, 'on');
  });

  test('Open in browser: a link only while the views are served; over '
      'TLS it is still this computer', () async {
    const held = GatewaySession(session: 's-1', exp: 1800000000);
    final s = service(webRoot: root);
    addTearDown(s.dispose);
    expect(s.openLink('a', held), isNull);

    await s.setOn(on: true);
    await s.attach(gateway, HttpClient.new);
    final link = s.openLink('a', held)!;
    expect(link.scheme, 'http');
    expect(link.host, '127.0.0.1');
    expect(await fetchHandoff(link, handoffCodeOf(link)!), held);
    expect(await fetchHandoff(link, handoffCodeOf(link)!), isNull);

    await s.setNetwork(on: true);
    final secure = s.openLink('a', held)!;
    expect(secure.scheme, 'https');
    expect(secure.host, '127.0.0.1');

    // What the browser is started with names no code: a private file
    // leads to the link.
    final page = File.fromUri(s.openPage('a', held)!);
    expect(page.uri.scheme, 'file');
    expect('${page.uri}', isNot(contains('handoff')));
    final text = page.readAsStringSync();
    expect(
      text.indexOf('<', text.indexOf('location.replace')),
      text.indexOf('</script>'),
    );
    final led = Uri.parse(
      RegExp(r'location\.replace\("([^"]+)"\)').firstMatch(text)!.group(1)!,
    );
    expect(led.origin, 'https://127.0.0.1:${secure.port}');
    expect(handoffCodeOf(led), isNotNull);
    if (!Platform.isWindows) {
      expect(page.statSync().modeString(), 'rw-------');
      expect(page.parent.statSync().modeString(), 'rwx------');
    }

    await s.setOn(on: false);
    expect(s.openLink('a', held), isNull);
    expect(s.openPage('a', held), isNull);
    expect(page.existsSync(), isFalse, reason: 'gone with the server');
  });
}
