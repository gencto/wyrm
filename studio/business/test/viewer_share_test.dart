// *Share views* (ADR 0057): the server runs while the setting is on and
// somebody is logged in, and says why it does not.
import 'dart:io';
import 'dart:typed_data';

import 'package:business/redux/services/viewer_share/viewer_share.dart';
import 'package:business/wyrm/views/viewer_handoff.dart';
import 'package:business/wyrm/views/viewer_tls.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:models/view_share_fault.dart';
import 'package:models/viewer_record.dart';
import 'package:models/viewer_record_problem.dart';
import 'package:storage/storage.dart';
import 'package:wyrm_client/wyrm_client.dart';

final class _Seen implements ViewerShareServiceListener {
  final all = <String>[];

  @override
  void onShare({
    int? port,
    ViewShareFault? fault,
    String? host,
    String? fingerprint,
    bool certified = false,
  }) {
    this.certified = certified;
    this.port = port;
    this.host = host;
    this.fingerprint = fingerprint;
    all.add(fault?.name ?? (port == null ? 'off' : 'on'));
  }

  @override
  void onRecord({
    required bool offered,
    required List<String> proposed,
    ViewerRecord? record,
  }) {
    this.offered = offered;
    this.proposed = proposed;
    this.record = record;
  }

  int? port;
  String? host;
  String? fingerprint;
  var certified = false;
  var offered = false;
  List<String> proposed = const [];
  ViewerRecord? record;
}

/// A gateway that answers renewals: `POST /api/viewers/<id>/certificate`.
final class _Renewals {
  late final HttpServer server;
  final asked = <String>[];
  Value answer = const VMap({});
  var status = 200;

  Uri get base => Uri.parse('http://127.0.0.1:${server.port}');

  Future<void> start() async {
    server = await HttpServer.bind(InternetAddress.loopbackIPv4, 0);
    server.listen((r) async {
      await r.drain<void>();
      asked.add(
        '${r.method} ${r.uri.path} '
        '${r.headers.value('authorization')}',
      );
      r.response
        ..statusCode = status
        ..headers.contentType = ContentType('application', 'cbor')
        ..add(answer.toCbor());
      await r.response.close();
    });
  }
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
    ViewerServers? records,
    ViewerKeys? keys,
  }) => ViewerShareService(
    records: records,
    keys: keys,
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

  group('this Studio as a viewer server the gateway knows', () {
    late _Renewals renewals;
    late ViewerServers records;
    late MemoryViewerKeys keys;
    late DateTime now;
    late ViewerShareService s;
    final ca = Uint8List.fromList([48, 3, 2, 1, 5]);

    int seconds(Duration ahead) =>
        now.add(ahead).millisecondsSinceEpoch ~/ 1000;

    /// The gateway's answer to [request]: a record at [names], whose
    /// certificate stands for them.
    ViewerRegistered made(
      ViewerRequest request, {
      String id = 'aa',
      List<String> names = const ['studio.plant.example'],
      int port = 0,
      Duration good = const Duration(days: 90),
    }) => ViewerRegistered(
      viewer: GatewayViewer(
        id: id,
        name: 'desk',
        names: names,
        port: port,
        by: 'user:admin',
        at: 0,
        enabled: true,
        keySha256: request.keySha256,
      ),
      issue: ViewerIssue(
        certificate: makeViewerCertificate(
          names,
          now: now,
          key: keys.read('new'),
        ).certPem,
        ca: ca,
        notAfter: seconds(good),
      ),
    );

    Future<GatewayInfo?> info() async => GatewayInfo(
      version: '0.5.0',
      tls: true,
      site: 'plant',
      ca: ca,
      features: const GatewayFeatures(viewers: true),
    );

    setUp(() async {
      now = DateTime.now();
      renewals = _Renewals();
      await renewals.start();
      records = ViewerServers(InMemoryKeyValueStorage());
      keys = MemoryViewerKeys();
      s = service(
        webRoot: root,
        records: records,
        keys: keys,
        clock: () => now,
      );
      await s.setOn(on: true);
      await s.setNetwork(on: true);
    });

    tearDown(() async {
      await s.dispose();
      await renewals.server.close(force: true);
    });

    /// The certificate the server presents on its port.
    Future<String> presented() async {
      String? shown;
      final client = HttpClient()
        ..badCertificateCallback = (cert, _, _) {
          shown = cert.pem;
          return true;
        };
      try {
        final req = await client.getUrl(
          Uri.parse('https://127.0.0.1:${seen.port}/viewer/x'),
        );
        await (await req.close()).drain<void>();
      } finally {
        client.close(force: true);
      }
      return viewerCertificateFacts(shown!)!.names.join(' ');
    }

    test('registered, other computers get the certificate of the site at '
        "the record's name; this computer's browser gets loopback", () async {
      await s.attach(renewals.base, HttpClient.new, info: info);
      await s.refresh();
      expect(seen.offered, isTrue);
      expect(seen.record, isNull);
      expect(seen.certified, isFalse);

      await s.keep(made(s.newRequest()), site: 'plant');
      expect(seen.certified, isTrue);
      expect(seen.host, 'studio.plant.example');
      expect(seen.fingerprint, isNull);
      expect(seen.record?.problem, isNull);
      expect(seen.record?.caFingerprint, certificateFingerprint(ca));
      expect(s.siteCa, ca);
      expect(await presented(), 'studio.plant.example');

      const held = GatewaySession(session: 's-1', exp: 1800000000);
      final link = s.openLink('a', held)!;
      expect((link.scheme, link.host), ('http', '127.0.0.1'));
      expect(link.port, isNot(seen.port));
      expect(await fetchHandoff(link, handoffCodeOf(link)!), held);

      // no key in what is stored beside the settings
      final kept = (await records.read()).single;
      expect(keys.read(kept.keySha256), isNotNull);
      expect(keys.read('new'), isNull);
      expect(kept.certificate, isNot(contains('PRIVATE')));
    });

    test('the record is found again at the next log-in, also at another '
        'address of the same broker, and at no other broker', () async {
      await s.attach(renewals.base, HttpClient.new, info: info);
      await s.keep(made(s.newRequest()), site: 'plant');
      await s.detach();
      expect(seen.record, isNull);

      await s.attach(renewals.base, HttpClient.new, info: info);
      expect(seen.record?.id, 'aa');

      final elsewhere = Uri.parse('http://127.0.0.1:9');
      await s.attach(elsewhere, HttpClient.new, info: info);
      await s.refresh();
      expect(seen.record?.id, 'aa');

      await s.attach(
        elsewhere,
        HttpClient.new,
        info: () async => GatewayInfo(
          version: '0.5.0',
          tls: true,
          site: 'plant',
          ca: Uint8List.fromList([9]),
          features: const GatewayFeatures(viewers: true),
        ),
      );
      await s.refresh();
      expect(seen.record, isNull, reason: 'the same site name, another CA');
    });

    test('disabled, removed or past its end: Studio serves with its own '
        'certificate again', () async {
      await s.attach(renewals.base, HttpClient.new, info: info);
      final request = s.newRequest();
      await s.keep(made(request), site: 'plant');
      await s.setEnabled(enabled: false);
      expect((seen.certified, seen.record?.enabled), (false, false));
      expect(seen.fingerprint, isNotNull);
      await s.setEnabled(enabled: true);
      expect(seen.certified, isTrue);

      // another admin removed it
      await s.saw(const []);
      expect(seen.certified, isFalse);
      expect(seen.record?.problem, ViewerRecordProblem.refused);

      await s.forget();
      expect(seen.record, isNull);
      expect(await records.read(), isEmpty);
      expect(keys.read(request.keySha256), isNull);

      await s.keep(
        made(s.newRequest(), good: const Duration(seconds: -1)),
        site: 'plant',
      );
      expect(seen.certified, isFalse);
      expect(seen.record?.problem, ViewerRecordProblem.expired);
    });

    test('an address this computer left, and another port, are said', () async {
      await s.attach(renewals.base, HttpClient.new, info: info);
      await s.keep(
        made(s.newRequest(), names: const ['192.0.2.77']),
        site: 'plant',
      );
      expect(seen.certified, isFalse);
      expect(seen.record?.problem, ViewerRecordProblem.address);

      final probe = await ServerSocket.bind(InternetAddress.loopbackIPv4, 0);
      final port = probe.port;
      await probe.close();
      await s.keep(made(s.newRequest(), id: 'bb', port: 1), site: 'plant');
      await s.setPort(port);
      expect(seen.certified, isTrue);
      expect(seen.record?.problem, ViewerRecordProblem.port);
      expect(await records.read(), hasLength(1), reason: 'one per gateway');
    });

    test('a registration whose answer was lost asks with the same key', () {
      expect(s.newRequest().keySha256, s.newRequest().keySha256);
    });

    test('with less than 30 days left the certificate is renewed with the '
        'same key and no session', () async {
      await s.attach(renewals.base, HttpClient.new, info: info);
      final request = s.newRequest();
      final first = made(request);
      final next = made(request, names: const ['studio.plant.example', 'new']);
      await s.keep(first, site: 'plant');
      await s.renewIfDue();
      expect(renewals.asked, isEmpty, reason: 'nothing is due');

      now = now.add(const Duration(days: 61));
      renewals.answer = VMap({
        'certificate': VStr(next.issue.certificate),
        'ca': VBytes(ca),
        'not_after': VInt(seconds(const Duration(days: 90))),
      });
      await s.renewIfDue();
      expect(renewals.asked, ['POST /api/viewers/aa/certificate null']);
      expect(await presented(), 'studio.plant.example new');
      expect(
        (await records.read()).single.notAfter,
        seconds(const Duration(days: 90)),
      );
    });

    test('a refused renewal is said; a gateway that cannot answer now is '
        'asked again', () async {
      Value refusal(String code, Status status, [String? name]) => VMap({
        'status': VInt(status.code),
        'message': const VStr('no'),
        'code': VStr(code),
        if (name != null) 'name': VStr(name),
      });
      await s.attach(renewals.base, HttpClient.new, info: info);
      await s.keep(
        made(s.newRequest(), good: const Duration(days: 20)),
        site: 'plant',
      );
      renewals
        ..status = 503
        ..answer = refusal('own_names_unknown', Status.notAvailable);
      await s.renewIfDue();
      expect(seen.record?.problem, isNull);
      expect(seen.certified, isTrue);

      renewals
        ..status = 422
        ..answer = refusal(
          'name_refused',
          Status.invalidMessage,
          'studio.plant.example',
        );
      await s.renewIfDue();
      expect(seen.record?.problem, ViewerRecordProblem.nameRefused);
      expect(seen.record?.refusedName, 'studio.plant.example');
      expect(seen.certified, isTrue, reason: 'it is good to its end');

      renewals
        ..status = 403
        ..answer = refusal('viewer_refused', Status.permissionDenied);
      await s.renewIfDue();
      expect(seen.record?.problem, ViewerRecordProblem.refused);
      expect(seen.certified, isFalse);
    });
  });
}
