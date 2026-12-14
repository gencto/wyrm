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
        File('${dir.path}/viewer.key').statSync().modeString(),
        'rw-------',
      );
    }
    // A key others may read is not used again: a new pair, private.
    if (!Platform.isWindows) {
      Process.runSync('chmod', ['644', '${dir.path}/viewer.key']);
      final other = keptViewerCertificate(dir.path, ['pc'], now: now);
      expect(other.fingerprint, isNot(first.fingerprint));
      expect(ownerOnly(File('${dir.path}/viewer.key')), isTrue);
      expect(File('${dir.path}/viewer.key.new').existsSync(), isFalse);
    }
    File('${dir.path}/viewer.crt').writeAsStringSync('broken');
    final fresh = keptViewerCertificate(dir.path, ['pc'], now: now);
    expect(fresh.fingerprint, isNot(first.fingerprint));
    // Without a directory each call makes its own.
    expect(
      keptViewerCertificate(null, ['pc'], now: now).fingerprint,
      isNot(fresh.fingerprint),
    );
  });
}
