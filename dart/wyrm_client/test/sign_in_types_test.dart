// The decoders of company sign-in (ADR 0060): shapes as
// `crates/wyrm-gateway/src/signin/api.rs` sends them, then malformed ones,
// and the calls against a fake gateway.

import 'dart:io';

import 'package:test/test.dart';
import 'package:wyrm_client/wyrm_client.dart';

Matcher _decodeError(String path) =>
    isA<DecodeError>().having((e) => e.path, 'path', path);

VArray _strs(List<String> l) => VArray([for (final s in l) VStr(s)]);

// `method_value` of an OIDC method.
VMap _oidc() => VMap({
  'id': const VStr('entra'),
  'kind': const VStr('oidc'),
  'label': const VStr('Entra ID'),
  'icon': const VStr('microsoft'),
  'reauth_days': const VInt(30),
  'role_map': VArray([
    VMap({'group': const VStr('g-eng'), 'role': const VStr('engineer')}),
  ]),
  'secret_set': const VBool(true),
  'secret_at': const VInt(1700000000),
  'from_file': const VBool(false),
  'issuer': const VStr('https://login.microsoftonline.com/t/v2.0'),
  'client_id': const VStr('wyrm'),
  'scopes': _strs(['openid', 'profile', 'offline_access']),
  'name_claim': const VStr('preferred_username'),
  'groups_claim': const VStr('groups'),
  'recheck_h': const VInt(4),
  'redirect_uri': const VStr('https://plant:8445/api/sso/entra/callback'),
  'discovered_at': const VInt(1700000100),
  'keys': const VInt(3),
});

// `method_value` of an LDAP method.
VMap _ldap() => VMap({
  'id': const VStr('corp'),
  'kind': const VStr('ldap'),
  'label': const VStr('CORP directory'),
  'icon': const VStr('directory'),
  'reauth_days': const VInt(30),
  'role_map': VArray([]),
  'secret_set': const VBool(false),
  'from_file': const VBool(true),
  'urls': _strs(['ldaps://dc1.corp', 'ldaps://dc2.corp']),
  'tls': const VStr('ldaps'),
  'bind_dn': const VStr('CN=wyrm,OU=svc,DC=corp'),
  'user_base': const VStr('DC=corp'),
  'user_filter': const VStr('(uid={user})'),
  'groups': const VStr('memberOf'),
  'nested': const VBool(true),
  'timeout_s': const VInt(5),
});

VMap _request({String state = 'open'}) => VMap({
  'id': const VStr('r1'),
  'user': const VStr('olena.k'),
  'message': const VStr('line 2, please'),
  'at': const VInt(100),
  'state': VStr(state),
});

void main() {
  group('GatewayInfo sign-in', () {
    final base = {
      'site': const VStr('plant'),
      'version': const VStr('0.9.0'),
      'tls': const VBool(true),
      'role': const VStr('active'),
      'devices': VMap({
        'enabled': const VBool(true),
        'max_per_user': const VInt(5),
        'password_every_days': const VInt(30),
        'idle_lock_max_min': const VInt(15),
        'step_up': const VStr('config'),
        'allow_device_credential': const VBool(false),
      }),
      'min_studio': const VStr('1.0.0'),
      'up': VArray([]),
    };

    test('an older gateway has no method and local accounts for all', () {
      final i = GatewayInfo.fromValue(VMap(base));
      expect(i.signIn, isEmpty);
      expect(i.local, LocalAccess.on);
    });

    test('the methods in order and the local mode', () {
      final i = GatewayInfo.fromValue(
        VMap({
          ...base,
          'sign_in': VArray([
            VMap({
              'id': const VStr('entra'),
              'kind': const VStr('oidc'),
              'label': const VStr('Entra ID'),
              'icon': const VStr('microsoft'),
              'reauth_days': const VInt(7),
            }),
            VMap({
              'id': const VStr('corp'),
              'kind': const VStr('ldap'),
              'label': const VStr('CORP'),
              'icon': const VStr('some-new-mark'),
            }),
          ]),
          'local': const VStr('admins_only'),
        }),
      );
      expect(i.signIn, const [
        SignInOption(
          id: 'entra',
          kind: SourceKind.oidc,
          label: 'Entra ID',
          icon: SignInIcon.microsoft,
          reauthDays: 7,
        ),
        // a mark this client does not know is the generic one; a gateway
        // older than `reauth_days` names no number
        SignInOption(id: 'corp', kind: SourceKind.ldap, label: 'CORP'),
      ]);
      expect(i.local, LocalAccess.adminsOnly);
    });

    test('a mode this client does not know is unknown (#269); one that is '
        'no text is refused by its field', () {
      final i = GatewayInfo.fromValue(
        VMap({...base, 'local': const VStr('sometimes')}),
      );
      expect(i.local, LocalAccess.unknown);
      expect(i.site, isNotEmpty);
      expect(LocalAccess.values.map((a) => a.name), [
        for (final m in LocalMode.values) LocalAccess.ofMode(m).name,
        'unknown',
      ]);
      expect(
        () => GatewayInfo.fromValue(VMap({...base, 'local': const VInt(1)})),
        throwsA(_decodeError('GatewayInfo.local')),
      );
    });

    test('a kind of method this client does not know is unknown, and the '
        'methods it knows still decode', () {
      final i = GatewayInfo.fromValue(
        VMap({
          ...base,
          'sign_in': VArray([
            VMap({
              'id': const VStr('x'),
              'kind': const VStr('saml'),
              'label': const VStr('X'),
              'reauth_days': const VInt(14),
            }),
            VMap({
              'id': const VStr('corp'),
              'kind': const VStr('ldap'),
              'label': const VStr('CORP'),
            }),
          ]),
        }),
      );
      expect(i.signIn, const [
        SignInOption(
          id: 'x',
          kind: SourceKind.unknown,
          label: 'X',
          reauthDays: 14,
        ),
        SignInOption(id: 'corp', kind: SourceKind.ldap, label: 'CORP'),
      ]);
      // a kind that is no text is still a malformed answer
      expect(
        () => GatewayInfo.fromValue(
          VMap({
            ...base,
            'sign_in': VArray([
              VMap({
                'id': const VStr('x'),
                'kind': const VInt(1),
                'label': const VStr('X'),
              }),
            ]),
          }),
        ),
        throwsA(_decodeError('GatewayInfo.sign_in[0].kind')),
      );
    });
  });

  group('GatewaySession', () {
    test('a session without a role says so, with the groups', () {
      final s = GatewaySession.fromValue(
        VMap({
          'session': const VStr('s'),
          'exp': const VInt(9),
          'code': const VStr('no_role'),
          'groups': _strs(['g1']),
        }),
      );
      expect(s.noRole, isTrue);
      expect(s.groups, ['g1']);
      final plain = GatewaySession.fromValue(
        VMap({'session': const VStr('s'), 'exp': const VInt(9)}),
      );
      expect(plain.noRole, isFalse);
      expect(plain.toString(), isNot(contains('session: s')));
    });
  });

  group('SignInMethodRecord', () {
    test('an OIDC method', () {
      final m = SignInMethodRecord.fromValue(_oidc());
      expect(m, isA<OidcMethodRecord>());
      m as OidcMethodRecord;
      expect(m.kind, SignInKind.oidc);
      expect(m.icon, SignInIcon.microsoft);
      expect(m.roleMap, const [RoleMapRow(group: 'g-eng', role: 'engineer')]);
      expect(m.secretAt, 1700000000);
      expect(m.keys, 3);
      expect(m.redirectUri, endsWith('/api/sso/entra/callback'));
    });

    test('an LDAP method', () {
      final m = SignInMethodRecord.fromValue(_ldap());
      m as LdapMethodRecord;
      expect(m.urls, hasLength(2));
      expect(m.tls, LdapTls.ldaps);
      expect(m.groups, LdapGroupsBy.memberOf);
      expect(m.secretSet, isFalse);
      expect(m.secretAt, isNull);
      expect(m.fromFile, isTrue);
    });

    test('a method without enabled is on; the body says which', () {
      final m = SignInMethodRecord.fromValue(_oidc());
      expect(m.enabled, isTrue);
      expect(m.toBody(create: false)['enabled'], const VBool(true));
      final off = SignInMethodRecord.fromValue(
        VMap({..._ldap().v, 'enabled': const VBool(false)}),
      );
      expect(off.enabled, isFalse);
      expect(off.toBody(create: false)['enabled'], const VBool(false));
    });

    test('a body carries what the gateway reads, the secret only when set', () {
      final m = SignInMethodRecord.fromValue(_oidc());
      final create = m.toBody(create: true, secret: 's3cret');
      expect(create['id'], const VStr('entra'));
      expect(create['kind'], const VStr('oidc'));
      expect(create['secret'], const VStr('s3cret'));
      expect(create.containsKey('redirect_uri'), isFalse);
      final edit = m.toBody(create: false);
      expect(edit.containsKey('id'), isFalse);
      expect(edit.containsKey('secret'), isFalse);
      expect(edit['recheck_h'], const VInt(4));
      // what it writes decodes to the same method
      final l = SignInMethodRecord.fromValue(_ldap()) as LdapMethodRecord;
      final body = l.toBody(create: true);
      expect(body['tls'], const VStr('ldaps'));
      expect(body['urls'], _strs(['ldaps://dc1.corp', 'ldaps://dc2.corp']));
    });

    test('a missing field is named', () {
      final v = _ldap()..v.remove('bind_dn');
      expect(
        () => SignInMethodRecord.fromValue(v),
        throwsA(_decodeError('SignInMethodRecord.bind_dn')),
      );
      expect(
        () => SignInSettings.fromValue(
          VMap({
            'methods': VArray([_oidc()..v['kind'] = const VStr('saml')]),
            'local': const VStr('on'),
            'local_set': const VBool(false),
          }),
        ),
        throwsA(_decodeError('SignInSettings.methods[0].kind')),
      );
    });
  });

  group('tests, requests, a person', () {
    test('the steps of a test and the person found', () {
      final r = SignInTestResult.fromValue(
        VMap({
          'steps': VArray([
            VMap({
              'step': const VStr('connect'),
              'state': const VStr('ok'),
              'ms': const VInt(12),
              'detail': const VStr('dc1.corp:636: ldaps'),
            }),
            VMap({
              'step': const VStr('a_new_step'),
              'state': const VStr('pending'),
              'ms': const VInt(0),
              'detail': const VStr(''),
            }),
          ]),
          'found': VMap({
            'name': const VStr('olena.k'),
            'dn': const VStr('CN=Olena,DC=corp'),
            'groups': _strs(['g1']),
            'roles': _strs(['engineer']),
          }),
        }),
      );
      expect(r.steps.first.kind, SignInStepKind.connect);
      expect(r.steps.first.ms, 12);
      expect(r.steps.last.kind, isNull);
      expect(r.steps.last.name, 'a_new_step');
      expect(r.steps.last.state, SignInStepState.pending);
      expect(r.found?.roles, ['engineer']);
    });

    test('a request, open and given', () {
      expect(
        AccessRequest.fromValue(_request()).state,
        AccessRequestState.open,
      );
      final given = AccessRequest.fromValue(
        VMap({
          ..._request(state: 'given').v,
          'answered_by': const VStr('user:admin'),
          'answered_at': const VInt(200),
          'role': const VStr('viewer'),
          'source': const VStr('entra'),
          'groups': _strs(['g1']),
        }),
      );
      expect(given.role, 'viewer');
      expect(given.until, isNull);
      expect(given.source, 'entra');
      expect(
        () => AccessRequest.listFromValue(VArray([_request(state: 'maybe')])),
        throwsA(_decodeError('AccessRequest[0].state')),
      );
    });

    test('where the person who asks stands', () {
      final a = AccessAsk.fromValue(
        VMap({
          'state': const VStr('open'),
          'roles': _strs([]),
          'request': _request(),
        }),
      );
      expect(a.state, AccessAskState.open);
      expect(a.request?.id, 'r1');
      final none = AccessAsk.fromValue(
        VMap({'state': const VStr('none'), 'roles': _strs([])}),
      );
      expect(none.request, isNull);
    });

    test('a company user and a local one', () {
      final u = GatewayUserDetail.fromValue(
        VMap({
          'name': const VStr('olena.k'),
          'disabled': const VBool(false),
          'roles': _strs(['engineer', 'operator']),
          'devices': const VInt(1),
          'source': const VStr('entra'),
          'source_label': const VStr('Entra ID'),
          'source_kind': const VStr('oidc'),
          'subject': const VStr('s-1'),
          'groups': _strs(['g-eng']),
          'group_roles': _strs(['engineer']),
          'signed_in': const VInt(100),
          'checked': const VInt(200),
          'by_hand': VArray([
            VMap({
              'role': const VStr('operator'),
              'by': const VStr('user:admin'),
              'at': const VInt(150),
              'until': const VInt(999),
            }),
          ]),
        }),
      );
      expect(u.isLocal, isFalse);
      expect(u.sourceKind, SourceKind.oidc);
      expect(u.byHand.single.until, 999);
      // a kind this client does not know reads as unknown: the user still
      // reads (#269)
      final newer = GatewayUserDetail.fromValue(
        VMap({
          'name': const VStr('ivan'),
          'disabled': const VBool(false),
          'roles': _strs(['viewer']),
          'devices': const VInt(0),
          'source': const VStr('badge'),
          'source_kind': const VStr('saml'),
        }),
      );
      expect(newer.source, 'badge');
      expect(newer.sourceKind, SourceKind.unknown);
      final local = GatewayUserDetail.fromValue(
        VMap({
          'name': const VStr('admin'),
          'disabled': const VBool(false),
          'roles': _strs(['admin']),
          'devices': const VInt(0),
          'source': const VStr('local'),
        }),
      );
      expect(local.isLocal, isTrue);
      expect(local.sourceKind, isNull);
      expect(local.byHand, isEmpty);
    });
  });

  group('refusals', () {
    test('a directory that does not answer names its servers', () {
      final e = WyrmException.fromError(
        VMap({
          'status': VInt(Status.busy.code),
          'message': const VStr('the directory did not answer'),
          'code': const VStr('directory_unreachable'),
          'label': const VStr('CORP'),
          'hosts': _strs(['dc1.corp', 'dc2.corp']),
          'timeout_s': const VInt(5),
        }),
      );
      expect(e.signInRefusal, SignInRefusal.directoryUnreachable);
      expect(e.refusal, isNull);
      expect(e.facts.label, 'CORP');
      expect(e.facts.hosts, ['dc1.corp', 'dc2.corp']);
      expect(e.facts.timeoutS, 5);
    });

    test('an IdP, a name clash, a cancelled sign-in', () {
      final idp = WyrmException.fromError(
        VMap({
          'status': VInt(Status.busy.code),
          'message': const VStr('m'),
          'code': const VStr('idp_unreachable'),
          'label': const VStr('Entra ID'),
          'host': const VStr('login.microsoftonline.com'),
        }),
      );
      expect(idp.facts.hosts, ['login.microsoftonline.com']);
      final clash = WyrmException.fromError(
        VMap({
          'status': VInt(Status.permissionDenied.code),
          'message': const VStr('m'),
          'code': const VStr('name_clash'),
          'name': const VStr('olena'),
        }),
      );
      expect(clash.signInRefusal, SignInRefusal.nameClash);
      expect(clash.facts.name, 'olena');
      final cancelled = WyrmException.fromError(
        VMap({
          'status': VInt(Status.permissionDenied.code),
          'message': const VStr('m'),
          'code': const VStr('sso_cancelled'),
          'error': const VStr('access_denied'),
        }),
      );
      expect(cancelled.facts.detail, 'access_denied');
      // any other error has no facts
      expect(WyrmException.of(Status.busy, 'm').facts.isEmpty, isTrue);
    });
  });

  group('the calls', () {
    late HttpServer server;
    final seen = <String>[];
    final bodies = <String, Value>{};

    setUp(() async {
      seen.clear();
      bodies.clear();
      server = await HttpServer.bind(InternetAddress.loopbackIPv4, 0);
      server.listen((req) async {
        final bytes = await req.fold<List<int>>([], (a, b) => a..addAll(b));
        final key = '${req.method} ${req.uri}';
        seen.add(key);
        if (bytes.isNotEmpty) {
          bodies[key] = Value.fromCbor(bytes);
        }
        Value? answer;
        var status = 200;
        switch ((req.method, req.uri.path)) {
          case ('POST', '/api/login'):
            answer = VMap({
              'session': const VStr('sess'),
              'exp': const VInt(1),
              'code': const VStr('no_role'),
              'groups': _strs(['g1']),
            });
          case ('POST', '/api/sso/entra/start'):
            answer = VMap({
              'url': const VStr('https://idp/authorize?x=1'),
              'attempt': const VStr('att'),
            });
          case ('POST', '/api/sso/exchange'):
            // the gateway knows what an attempt is for; the client sends no session
            if ((bodies[key]! as VMap).v['attempt'] != const VStr('test')) {
              answer = VMap({
                'session': const VStr('sso'),
                'exp': const VInt(2),
              });
            } else {
              answer = VMap({
                'test': VMap({
                  'subject': const VStr('s-1'),
                  'name': const VStr('olena.k'),
                  'groups': _strs(['g1']),
                  'roles': _strs(['engineer']),
                  'claims': VArray([
                    VMap({
                      'name': const VStr('iss'),
                      'value': const VStr('https://idp'),
                    }),
                  ]),
                }),
              });
            }
          case ('POST', '/api/access-request'):
            answer = VMap({'id': const VStr('r1')});
          case ('GET', '/api/access-request'):
            answer = VMap({
              'state': const VStr('given'),
              'roles': _strs(['viewer']),
            });
          case ('GET', '/api/sign-in/methods'):
            answer = VMap({
              'methods': VArray([_oidc(), _ldap()]),
              'local': const VStr('admins_only'),
              'local_set': const VBool(false),
            });
          case ('POST', '/api/sign-in/methods/corp/test'):
            answer = VMap({'steps': VArray([])});
          case ('GET', '/api/access-requests'):
            answer = VArray([_request()]);
          case ('PUT', '/api/sign-in/local'):
            status = 403;
            answer = VMap({
              'status': VInt(Status.permissionDenied.code),
              'message': const VStr('no'),
            });
          default:
            answer = VMap({'ok': const VBool(true)});
        }
        req.response.statusCode = status;
        req.response.headers.contentType = ContentType('application', 'cbor');
        req.response.add(answer.toCbor());
        await req.response.close();
      });
    });

    tearDown(() => server.close(force: true));

    Uri base() => Uri.parse('http://127.0.0.1:${server.port}');

    test('a login names its method and may have no role', () async {
      final gw = await WyrmGateway.login(
        base(),
        user: 'olena.k',
        password: 'pw',
        method: 'corp',
      );
      addTearDown(gw.dispose);
      expect(gw.noRole, isTrue);
      expect(gw.groups, ['g1']);
      expect(
        (bodies['POST /api/login']! as VMap).v['method'],
        const VStr('corp'),
      );
      expect(await gw.askAccess('please'), 'r1');
      final a = await gw.accessAsk(
        wait: const Duration(seconds: 20),
        have: AccessAskState.open,
      );
      expect(a.state, AccessAskState.given);
      expect(seen, contains('GET /api/access-request?wait=20&have=open'));
    });

    test('the browser sign-in: start, exchange, a test', () async {
      final started = await WyrmGateway.ssoStart(
        base(),
        'entra',
        returnTo: 'wyrm-studio://sso',
        challenge: 'c' * 43,
      );
      expect(started.attempt, 'att');
      final start = bodies['POST /api/sso/entra/start']! as VMap;
      expect(start.v['return'], const VStr('wyrm-studio://sso'));
      expect(start.v.containsKey('purpose'), isFalse);
      final gw = await WyrmGateway.ssoLogin(
        base(),
        attempt: 'att',
        code: 'code',
        verifier: 'v' * 43,
      );
      addTearDown(gw.dispose);
      expect(gw.noRole, isFalse);
      await gw.ssoStartAs(
        'entra',
        purpose: SsoPurpose.test,
        returnTo: 'http://127.0.0.1:5000/sso',
        challenge: 'c' * 43,
      );
      expect(
        (bodies['POST /api/sso/entra/start']! as VMap).v['purpose'],
        const VStr('test'),
      );
      final t = await gw.ssoTestResult(
        attempt: 'test',
        code: 'code',
        verifier: 'v' * 43,
      );
      expect(t.roles, ['engineer']);
      expect(t.claims.single.name, 'iss');
    });

    test('the Access API', () async {
      final gw = await WyrmGateway.ssoLogin(
        base(),
        attempt: 'a',
        code: 'c',
        verifier: 'v' * 43,
      );
      addTearDown(gw.dispose);
      final s = await gw.signInSettings();
      expect(s.methods, hasLength(2));
      expect(s.local, LocalMode.adminsOnly);
      await gw.addSignInMethod(s.methods.first, secret: 'x');
      await gw.editSignInMethod(s.methods.last);
      await gw.removeSignInMethod('corp');
      await gw.testSignInMethod('corp', user: 'olena.k');
      expect((await gw.accessRequests()).single.user, 'olena.k');
      await gw.giveAccess('r1', 'viewer', until: 99);
      await gw.declineAccess('r1');
      await gw.addHandRole('olena.k', 'operator');
      await gw.dropHandRole('olena.k', 'operator');
      await gw.signOutUser('olena.k');
      expect(
        seen,
        containsAll([
          'POST /api/sign-in/methods',
          'PUT /api/sign-in/methods/corp',
          'DELETE /api/sign-in/methods/corp',
          'POST /api/sign-in/methods/corp/test',
          'POST /api/access-requests/r1/give',
          'POST /api/access-requests/r1/decline',
          'POST /api/users/olena.k/hand-roles',
          'DELETE /api/users/olena.k/hand-roles/operator',
          'POST /api/users/olena.k/sign-out',
        ]),
      );
      expect((bodies['POST /api/access-requests/r1/give']! as VMap).v, {
        'role': const VStr('viewer'),
        'until': const VInt(99),
      });
      expect((bodies['POST /api/sign-in/methods/corp/test']! as VMap).v, {
        'user': const VStr('olena.k'),
      });
      await expectLater(
        gw.setLocalMode(LocalMode.off),
        throwsA(isA<WyrmException>()),
      );
      expect(
        (bodies['PUT /api/sign-in/local']! as VMap).v['mode'],
        const VStr('off'),
      );
    });
  });
}
