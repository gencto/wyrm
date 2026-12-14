// Studio's own certificate for sharing views off this computer (ADR 0057).
import 'dart:convert';
import 'dart:io';

import 'package:business/wyrm/views/viewer_tls.dart';
import 'package:flutter_test/flutter_test.dart';

void main() {
  final now = DateTime.utc(2026, 12, 14);

  test('a server presents the certificate; a client that pins its '
      'fingerprint reads through it', () async {
    HttpOverrides.global = null;
    final made = makeViewerCertificate(['studio-pc', 'localhost'], now: now);
    expect(
      made.fingerprint,
      matches(RegExp(r'^([0-9A-F]{2}:){31}[0-9A-F]{2}$')),
    );
    expect(made.keyPem, contains('PRIVATE KEY'));
    expect('$made', isNot(contains('PRIVATE')));

    final server = await HttpServer.bindSecure(
      InternetAddress.loopbackIPv4,
      0,
      made.context(),
    );
    server.listen((r) async {
      r.response.write('ok');
      await r.response.close();
    });
    addTearDown(() => server.close(force: true));

    // Nothing signs it: a plain client refuses.
    final plain = HttpClient();
    addTearDown(() => plain.close(force: true));
    await expectLater(
      plain.getUrl(Uri.parse('https://localhost:${server.port}/')),
      throwsA(isA<HandshakeException>()),
    );

    String? seen;
    final pinned = HttpClient()
      ..badCertificateCallback = (cert, _, _) {
        seen = ViewerCertificate(certPem: cert.pem, keyPem: '').fingerprint;
        return seen == made.fingerprint;
      };
    addTearDown(() => pinned.close(force: true));
    final req = await pinned.getUrl(
      Uri.parse('https://localhost:${server.port}/'),
    );
    final res = await req.close();
    expect(await utf8.decodeStream(res), 'ok');
    expect(seen, made.fingerprint);
  });

  test('the certificate is kept: the same one on the next start, a new one '
      'when the kept pair does not read', () {
    final dir = Directory.systemTemp.createTempSync('viewer-tls');
    addTearDown(() => dir.deleteSync(recursive: true));
    final first = keptViewerCertificate(dir.path, ['pc'], now: now);
    final again = keptViewerCertificate(dir.path, ['pc'], now: now);
    expect(again.fingerprint, first.fingerprint);
    if (!Platform.isWindows) {
      expect(
        File('${dir.path}/viewer-tls/viewer.key').statSync().modeString(),
        'rw-------',
      );
    }
    // A key others may read is not used again: a new pair, private.
    if (!Platform.isWindows) {
      Process.runSync('chmod', ['644', '${dir.path}/viewer-tls/viewer.key']);
      final other = keptViewerCertificate(dir.path, ['pc'], now: now);
      expect(other.fingerprint, isNot(first.fingerprint));
      expect(ownerOnly(File('${dir.path}/viewer-tls/viewer.key')), isTrue);
      expect(
        File('${dir.path}/viewer-tls/viewer.key.new').existsSync(),
        isFalse,
      );
    }
    File('${dir.path}/viewer-tls/viewer.crt').writeAsStringSync('broken');
    final fresh = keptViewerCertificate(dir.path, ['pc'], now: now);
    expect(fresh.fingerprint, isNot(first.fingerprint));
    // Without a directory each call makes its own.
    expect(
      keptViewerCertificate(null, ['pc'], now: now).fingerprint,
      isNot(fresh.fingerprint),
    );
  });

  test('a client that trusts the certificate reaches the server by an '
      'address the certificate names, and by no other name', () async {
    HttpOverrides.global = null;
    final made = makeViewerCertificate(
      ['studio-pc', 'bad name!'],
      addresses: ['127.0.0.1', '10.0.0.7', 'not-an-address'],
      now: DateTime.now().toUtc(),
    );
    final facts = viewerCertificateFacts(made.certPem)!;
    expect(facts.names, ['studio-pc', '127.0.0.1', '10.0.0.7']);
    expect(
      facts.until.difference(DateTime.now()).inDays,
      inInclusiveRange(viewerCertificateDays - 2, viewerCertificateDays),
    );

    final server = await HttpServer.bindSecure(
      InternetAddress.loopbackIPv4,
      0,
      made.context(),
    );
    server.listen((r) async {
      r.response.write('ok');
      await r.response.close();
    });
    addTearDown(() => server.close(force: true));

    // No callback that waves a fault through: the name check is the
    // platform's own.
    final client = HttpClient(
      context: SecurityContext()
        ..setTrustedCertificatesBytes(utf8.encode(made.certPem)),
    );
    addTearDown(() => client.close(force: true));
    final req = await client.getUrl(
      Uri.parse('https://127.0.0.1:${server.port}/'),
    );
    expect(await utf8.decodeStream(await req.close()), 'ok');
    await expectLater(
      client.getUrl(Uri.parse('https://localhost:${server.port}/')),
      throwsA(isA<HandshakeException>()),
    );
  });

  test('the kept certificate is made again near its end and for a new '
      'address, and keeps the addresses it had', () {
    final dir = Directory.systemTemp.createTempSync('viewer-renew');
    addTearDown(() => dir.deleteSync(recursive: true));
    ViewerCertificate at(DateTime now, List<String> addresses) =>
        keptViewerCertificate(dir.path, ['pc'], addresses: addresses, now: now);

    final first = at(now, ['10.0.0.7']);
    expect(at(now, ['10.0.0.7']).fingerprint, first.fingerprint);
    // well inside its time: the same
    final later = now.add(
      const Duration(
        days: viewerCertificateDays - viewerCertificateRenewDays - 2,
      ),
    );
    expect(at(later, ['10.0.0.7']).fingerprint, first.fingerprint);

    // fewer than 30 days left: a new one
    final due = now.add(
      const Duration(days: viewerCertificateDays - viewerCertificateRenewDays),
    );
    final second = at(due, ['10.0.0.7']);
    expect(second.fingerprint, isNot(first.fingerprint));
    expect(at(due, ['10.0.0.7']).fingerprint, second.fingerprint);

    // another network: a new one that names both addresses, so going
    // back makes no third
    final moved = at(due, ['192.168.1.20']);
    expect(moved.fingerprint, isNot(second.fingerprint));
    expect(viewerCertificateFacts(moved.certPem)!.names, [
      'pc',
      '192.168.1.20',
      '10.0.0.7',
    ]);
    expect(at(due, ['10.0.0.7']).fingerprint, moved.fingerprint);
    expect(viewerCertificateFacts('broken'), isNull);
  });

  test('a certificate that ends after 2049 still reads its dates', () {
    final late = makeViewerCertificate(['pc'], now: DateTime.utc(2048, 6));
    final until = viewerCertificateFacts(late.certPem)!.until;
    expect(until.year, 2050);
    late.context();
  });

  test('asking whether a new pair is due writes nothing; more addresses '
      'than a certificate names do not make it due for ever', () {
    final dir = Directory.systemTemp.createTempSync('viewer-due');
    addTearDown(() => dir.deleteSync(recursive: true));
    final many = [for (var i = 1; i <= 40; i++) '10.0.0.$i'];
    expect(
      viewerCertificateDue(dir.path, ['pc'], addresses: many, now: now),
      isTrue,
    );
    expect(dir.listSync(), isEmpty);
    final made = keptViewerCertificate(
      dir.path,
      ['pc'],
      addresses: many,
      now: now,
    );
    expect(
      viewerCertificateFacts(made.certPem)!.names.length,
      1 + viewerCertificateAddresses,
    );
    expect(
      viewerCertificateDue(dir.path, ['pc'], addresses: many, now: now),
      isFalse,
    );
    if (!Platform.isWindows) {
      expect(
        Directory('${dir.path}/viewer-tls').statSync().modeString(),
        'rwx------',
      );
      // a link in place of the key is not a key
      final key = File('${dir.path}/viewer-tls/viewer.key');
      final real = File('${dir.path}/elsewhere')
        ..writeAsStringSync(key.readAsStringSync());
      Process.runSync('chmod', ['600', real.path]);
      key.deleteSync();
      Link(key.path).createSync(real.path);
      expect(ownerOnly(key), isFalse);
    }
  });
}
