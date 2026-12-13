// The identity attributes of ADR 0061 on the Dart side: `/api/me` with and
// without them, a method's mapping both ways, and the rows a test shows.

import 'dart:convert';

import 'package:test/test.dart';
import 'package:wyrm_client/wyrm_client.dart';

VMap _me(Map<String, Value> more) => VMap({
  'sub': const VStr('olena.k'),
  'roles': VArray([const VStr('operator')]),
  'grants': VArray([]),
  'max': const VStr('write'),
  'exp': const VInt(1000),
  'site': const VStr('plant'),
  ...more,
});

const _jpeg = [0xFF, 0xD8, 0xFF, 0xE0];

void main() {
  group('GatewayIdentity attributes', () {
    test('an answer without them (an older gateway) reads as none', () {
      final me = GatewayIdentity.fromValue(_me({}));
      expect(me.attrs, isEmpty);
      expect(me.attrsAt, isNull);
      expect(me.attrsState, AttrState.none);
    });

    test('values by type, a photo as bytes, an unknown state as none', () {
      final me = GatewayIdentity.fromValue(
        _me({
          'attrs': VMap({
            'department': const VStr('Packaging'),
            'teams': VArray([const VStr('a'), const VStr('b')]),
            'email_ok': const VBool(true),
            'floor': const VInt(3),
            'ratio': const VFloat(0.5),
            'photo': VStr('data:image/jpeg;base64,${base64Encode(_jpeg)}'),
            // not an image this client shows: not a value
            'svg': const VStr('data:image/svg+xml;base64,PHN2Zz4='),
          }),
          'attrs_at': const VInt(900),
          'attrs_state': const VStr('fresh'),
        }),
      );
      expect(me.attrs['department'], const IdentityAttr.text('Packaging'));
      expect(me.attrs['teams'], const IdentityAttr.list(['a', 'b']));
      expect(me.attrs['email_ok'], const IdentityAttr.flag(true));
      expect(me.attrs['floor'], const IdentityAttr.number(3));
      expect(me.attrs['ratio'], const IdentityAttr.number(0.5));
      final photo = me.attrs['photo']! as IdentityImage;
      expect(photo.media, 'image/jpeg');
      expect(photo.bytes, _jpeg);
      expect(me.attrs.containsKey('svg'), isFalse);
      expect(me.attrsAt, 900);
      expect(me.attrsState, AttrState.fresh);
      final later = GatewayIdentity.fromValue(
        _me({'attrs_state': const VStr('archived')}),
      );
      expect(later.attrsState, AttrState.none);
    });
  });

  group('a method mapping', () {
    VMap oidc(Map<String, Value> more) => VMap({
      'id': const VStr('entra'),
      'kind': const VStr('oidc'),
      'label': const VStr('Microsoft'),
      'reauth_days': const VInt(30),
      'role_map': VArray([]),
      'secret_set': const VBool(true),
      'from_file': const VBool(false),
      'issuer': const VStr('https://login.microsoftonline.com/t/v2.0'),
      'client_id': const VStr('wyrm'),
      'scopes': VArray([const VStr('openid')]),
      'name_claim': const VStr('preferred_username'),
      'groups_claim': const VStr('groups'),
      'recheck_h': const VInt(4),
      ...more,
    });

    test('none: the body clears nothing it does not know', () {
      final m = SignInMethodRecord.fromValue(oidc({}));
      expect(m.attributes, isNull);
      final body = m.toBody(create: false);
      expect(body['attributes'], VArray([]));
      expect(body['attributes_from'], const VStr('id_token'));
    });

    test('round trip', () {
      final m = SignInMethodRecord.fromValue(
        oidc({
          'attributes': VArray([
            VMap({
              'name': const VStr('country'),
              'from': const VStr('address'),
              'type': const VStr('text'),
              'field': const VStr('country'),
            }),
            VMap({
              'name': const VStr('manager'),
              'from': const VStr('manager'),
              'type': const VStr('list'),
              'transform': const VStr('rdn'),
            }),
            VMap({
              'name': const VStr('photo'),
              'from': const VStr('picture'),
              'type': const VStr('image'),
            }),
          ]),
          'attributes_from': const VStr('userinfo'),
          'picture_hosts': VArray([const VStr('lh3.googleusercontent.com')]),
        }),
      );
      final a = m.attributes!;
      expect(a.from, AttrSource.userInfo);
      expect(a.rows[0].field, 'country');
      expect(a.rows[1].transform, AttrTransform.rdn);
      expect(a.rows[2].type, AttrType.image);
      expect(a.pictureHosts, ['lh3.googleusercontent.com']);
      final body = m.toBody(create: false);
      final again = SignInMethodRecord.fromValue(
        oidc({
          'attributes': body['attributes']!,
          'attributes_from': body['attributes_from']!,
          'picture_hosts': body['picture_hosts']!,
        }),
      );
      expect(again.attributes, a);
    });
  });

  group('tests', () {
    test('an OIDC test: rows with a value, a problem, a cut', () {
      final t = SsoTest.fromValue(
        VMap({
          'subject': const VStr('s'),
          'name': const VStr('olena'),
          'groups': VArray([]),
          'roles': VArray([]),
          'claims': VArray([]),
          'attributes': VArray([
            VMap({
              'name': const VStr('department'),
              'from': const VStr('department'),
              'value': const VStr('Packaging'),
            }),
            VMap({
              'name': const VStr('photo'),
              'from': const VStr('picture'),
              'problem': const VStr('host_not_listed'),
            }),
            VMap({
              'name': const VStr('teams'),
              'from': const VStr('teams'),
              'value': VArray([const VStr('a')]),
              'cut': const VInt(8),
            }),
            VMap({
              'name': const VStr('x'),
              'from': const VStr('x'),
              'problem': const VStr('something_new'),
            }),
          ]),
        }),
      );
      expect(t.attributes[0].value, const IdentityAttr.text('Packaging'));
      expect(t.attributes[1].problem, AttrProblem.hostNotListed);
      expect(t.attributes[2].cut, 8);
      expect(t.attributes[3].problem, isNull);
      expect(t.attributes[3].problemName, 'something_new');
    });

    test('an OIDC test from an older gateway has no rows', () {
      final t = SsoTest.fromValue(
        VMap({
          'subject': const VStr('s'),
          'name': const VStr('olena'),
          'groups': VArray([]),
          'roles': VArray([]),
          'claims': VArray([]),
        }),
      );
      expect(t.attributes, isEmpty);
    });

    test('an LDAP test: the names on the entry and the rows', () {
      final r = SignInTestResult.fromValue(
        VMap({
          'steps': VArray([]),
          'found': VMap({
            'name': const VStr('olena.k'),
            'dn': const VStr('uid=olena.k'),
            'groups': VArray([]),
            'roles': VArray([]),
            'names': VArray([const VStr('displayName'), const VStr('mail')]),
            'attributes': VArray([
              VMap({
                'name': const VStr('badge'),
                'from': const VStr('jpegPhoto'),
                'problem': const VStr('binary'),
              }),
            ]),
          }),
        }),
      );
      expect(r.found!.names, ['displayName', 'mail']);
      expect(r.found!.attributes.single.problem, AttrProblem.binary);
    });

    test('a user page carries the attributes', () {
      final u = GatewayUserDetail.fromValue(
        VMap({
          'name': const VStr('olena.k'),
          'disabled': const VBool(false),
          'roles': VArray([]),
          'devices': const VInt(0),
          'source': const VStr('corp'),
          'attrs': VMap({'phone': const VStr('+380')}),
          'attrs_state': const VStr('stale'),
          'attrs_at': const VInt(5),
        }),
      );
      expect(u.attrs['phone'], const IdentityAttr.text('+380'));
      expect(u.attrsState, AttrState.stale);
    });
  });
}
