// Cloudflare Access in front of a gateway (ADR 0080): the service token of
// this computer, who it is shown to, and how the log-in page asks for it.
import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'package:business/dependencies.dart';
import 'package:business/redux/login/actions/forget_access_token_action.dart';
import 'package:business/redux/login/actions/keep_access_token_action.dart';
import 'package:business/redux/login/actions/log_in_action.dart';
import 'package:business/redux/login/actions/probe_gateway_action.dart';
import 'package:business/redux/login/actions/set_gateway_action.dart';
import 'package:business/redux/login/actions/set_password_action.dart';
import 'package:business/redux/login/actions/set_user_action.dart';
import 'package:business/redux/selectors.dart';
import 'package:business/redux/store.dart';
import 'package:business/wyrm/access_token.dart';
import 'package:business/wyrm/discovery.dart';
import 'package:business/wyrm/log_in_page.dart';
import 'package:business/wyrm/session.dart';
import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:models/access_token_ask.dart';
import 'package:models/answer_fault.dart';
import 'package:models/ca_pin.dart';
import 'package:models/log_in_step.dart';
import 'package:models/login_failure.dart';
import 'package:storage/storage.dart';

import 'support/fake_wyrm.dart';
import 'support/test_tls.dart';

/// A log-in whose gateway is behind Access until [tokens] holds `good`.
final class _Behind extends FakeLogin {
  _Behind(this.tokens);

  final AccessTokens tokens;

  @override
  Future<GatewayProbe> probe(
    GatewayAddress gateway, {
    Duration timeout = const Duration(seconds: 5),
  }) async => switch (tokens.read(gateway.origin)?.secret) {
    null => const GatewayProbe.noAnswer(
      AnswerFault.access(AccessTokenAsk.token),
    ),
    'good' => const GatewayProbe.answered(12),
    _ => const GatewayProbe.noAnswer(
      AnswerFault.access(AccessTokenAsk.refused),
    ),
  };
}

/// The certificate of [pem], DER in base64.
String _der(String pem) =>
    const LineSplitter().convert(pem).where((l) => !l.startsWith('-')).join();

void main() {
  final token = AccessToken.of('id.access', 'good')!;

  group('AccessToken', () {
    test('takes the values, and the header lines of the dashboard', () {
      final t = AccessToken.of(
        'CF-Access-Client-Id: 88bf.access',
        ' cf-access-client-secret: s3 \n',
      )!;
      expect(t.id, '88bf.access');
      expect(t.secret, 's3');
      expect('$t', isNot(contains('s3')));
    });

    test('refuses what is no header value', () {
      for (final bad in ['', ' ', 'a b', 'a\r\nX-Evil: 1', 'é', 'x' * 257]) {
        expect(AccessToken.of(bad, 's'), isNull, reason: bad);
        expect(AccessToken.of('id', bad), isNull, reason: bad);
      }
    });
  });

  group('FileAccessTokens', () {
    late Directory dir;
    setUp(() => dir = Directory.systemTemp.createTempSync('access-tokens'));
    tearDown(() => dir.deleteSync(recursive: true));

    File only() => Directory(
      '${dir.path}/${FileAccessTokens.folder}',
    ).listSync().whereType<File>().single;

    test('keeps a token for the next start, for its gateway alone', () {
      FileAccessTokens(dir.path).write('https://a', token);

      final next = FileAccessTokens(dir.path);
      expect(next.read('https://a')?.secret, 'good');
      expect(next.read('https://b'), isNull);
      expect(only().path, isNot(contains('https')));

      next.delete('https://a');
      expect(next.read('https://a'), isNull);
      expect(FileAccessTokens(dir.path).read('https://a'), isNull);
    });

    test('a file others may read is no token', () {
      FileAccessTokens(dir.path).write('https://a', token);
      expect(only().statSync().mode & 0x3F, 0);

      Process.runSync('chmod', ['644', only().path]);
      expect(FileAccessTokens(dir.path).read('https://a'), isNull);
    }, skip: Platform.isWindows ? 'no file modes' : false);
  });

  group('the folder beside the settings', () {
    late Directory dir;
    setUp(() => dir = Directory.systemTemp.createTempSync('settings-folder'));
    tearDown(() => dir.deleteSync(recursive: true));

    test('is the one of the settings file', () async {
      final settings = await openSettings(directory: dir.path);
      expect(settingsFolder(settings), dir.path);
    });

    test('is none in a browser, where the path names no file', () async {
      // Studio as a page stopped at its start on `File.parent` (`dart:io`
      // has no file system there): the keys are kept in memory instead.
      final settings = await openSettings(directory: dir.path);
      expect(settingsFolder(settings, web: true), isNull);
    });

    test('is none for settings in memory', () {
      expect(settingsFolder(InMemoryKeyValueStorage()), isNull);
    });
  });

  group('over TLS', () {
    late HttpServer server;
    late Uri base;
    // what each request came with, by path
    final seen = <String, String?>{};

    setUp(() async {
      HttpOverrides.global = null;
      seen.clear();
      final ctx = SecurityContext()
        ..useCertificateChainBytes(utf8.encode(testChainPem))
        ..usePrivateKeyBytes(utf8.encode(testKeyPem));
      // Access, then a gateway that asks for a session
      server = await HttpServer.bindSecure('127.0.0.1', 0, ctx)
        ..listen((r) {
          final secret = r.headers.value(AccessToken.secretHeader);
          seen[r.uri.path] = secret;
          final out = r.response;
          if (secret != 'good') {
            out
              ..statusCode = HttpStatus.found
              ..headers.set('location', '/cdn-cgi/access/login/gw');
          } else if (r.uri.path == '/moved') {
            out
              ..statusCode = HttpStatus.found
              ..headers.set('location', '/elsewhere');
          } else {
            out.statusCode = HttpStatus.unauthorized;
          }
          unawaited(out.close());
        });
      base = Uri.parse('https://127.0.0.1:${server.port}');
    });
    tearDown(() => server.close(force: true));

    GatewayTrust trust(AccessTokens tokens) => GatewayTrust(
      {
        base.origin: CaPin(
          origin: base.origin,
          ca: _der(testCaPem),
          code: caCode(base64Decode(_der(testCaPem))),
        ),
      }.lock,
      tokens,
    );

    test('the probe says what Access waits for, and passes with the '
        'token', () async {
      final tokens = MemoryAccessTokens();
      final login = GatewayLogin(trust: () => trust(tokens));
      final at = addressOf(base);

      expect(
        (await login.probe(at)).why,
        const AnswerFault.access(AccessTokenAsk.token),
      );
      expect(seen.keys, ['/api/me'], reason: 'the redirect is not followed');

      tokens.write(base.origin, AccessToken.of('id', 'old')!);
      expect(
        (await login.probe(at)).why,
        const AnswerFault.access(AccessTokenAsk.refused),
      );

      tokens.write(base.origin, token);
      expect((await login.probe(at)).answered, isTrue);
    });

    test('the token goes to its own origin only, and not on to a '
        'redirect', () async {
      final mine = trust(MemoryAccessTokens({base.origin: token})).client();
      final res = await (await mine.getUrl(base.resolve('/moved'))).close();
      await res.drain<void>();
      mine.close();
      expect(res.statusCode, HttpStatus.found);
      expect(seen, {'/moved': 'good'});

      seen.clear();
      final other = trust(MemoryAccessTokens({'https://b': token})).client();
      final req = await other.getUrl(base.resolve('/x'))
        ..followRedirects = false;
      await (await req.close()).drain<void>();
      other.close();
      expect(seen, {'/x': null});
    });
  });

  test('only what is not the gateway’s own answer is Access’s', () async {
    final server = await HttpServer.bind('127.0.0.1', 0);
    addTearDown(() => server.close(force: true));
    server.listen((r) {
      final out = r.response..statusCode = HttpStatus.forbidden;
      if (r.uri.path != '/plain') {
        out.headers.set('cf-ray', '1-FRA');
      }
      if (r.uri.path == '/gateway') {
        out.headers.contentType = ContentType('application', 'cbor');
      }
      unawaited(out.close());
    });
    final http = HttpClient();
    Future<bool> access(String path) async {
      final req = await http.getUrl(
        Uri.parse('http://127.0.0.1:${server.port}$path'),
      );
      final res = await req.close();
      await res.drain<void>();
      return accessAnswered(res.statusCode, res.headers);
    }

    expect(await access('/strict'), isTrue);
    expect(await access('/gateway'), isFalse);
    expect(await access('/plain'), isFalse);
    http.close();
  });

  group('the log-in page', () {
    const gateway = 'https://wyrm.example.com';

    test('asks for a token, says a bad one, and goes on with a good '
        'one', () async {
      final tokens = MemoryAccessTokens();
      final s = fakeStore(login: _Behind(tokens), accessTokens: tokens);
      SelectLogin login() => SelectLogin(s.state);
      await s.dispatchAndWait(SetGatewayAction(gateway));
      await s.dispatchAndWait(ProbeGatewayAction());

      expect(login().accessAsked?.ask, AccessTokenAsk.token);
      expect(login().accessAsked?.host, 'wyrm.example.com');
      expect(login().broker.reach, BrokerReach.accessAsked);
      expect(login().pageStep, LogInStep.way);

      await s.dispatchAndWait(KeepAccessTokenAction('a b', 'x'));
      expect(login().accessAsked?.ask, AccessTokenAsk.invalid);
      expect(tokens.read(gateway), isNull);

      await s.dispatchAndWait(KeepAccessTokenAction('id', 'old'));
      expect(login().accessAsked?.ask, AccessTokenAsk.refused);
      expect('${s.state}', isNot(contains('old')));

      await s.dispatchAndWait(ForgetAccessTokenAction());
      expect(tokens.read(gateway), isNull);
      expect(login().accessAsked?.ask, AccessTokenAsk.token);

      await s.dispatchAndWait(KeepAccessTokenAction('id', 'good'));
      expect(login().accessAsked, isNull);
      expect(login().broker.reach, BrokerReach.answered);
      expect(login().pageStep, LogInStep.signIn);
    });

    test('a log-in that Access stopped asks too, and its alert goes with a '
        'good token', () async {
      final tokens = MemoryAccessTokens();
      final s = fakeStore(login: _Behind(tokens), accessTokens: tokens);
      await s.dispatchAndWait(SetGatewayAction(gateway));
      await s.dispatchAndWait(SetUserAction('olena'));
      await s.dispatchAndWait(SetPasswordAction('typed'));
      await s.dispatchAndWait(LogInAction());
      expect(s.state.login.failure, LoginFailure.unreachable);
      expect(
        SelectLogin(s.state).accessAsked?.ask,
        AccessTokenAsk.token,
      );

      await s.dispatchAndWait(KeepAccessTokenAction('id', 'good'));
      expect(s.state.login.failure, isNull);
      expect(s.state.login.password, 'typed');
    });
  });
}
