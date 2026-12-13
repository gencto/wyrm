import 'package:business/wyrm/attr_presets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wyrm_client/wyrm_client.dart';

/// The suggestions of Access › Sign-in for identity attributes (ADR 0061
/// §2.10): rows an admin adds and then trims, never defaults of the gateway.
void main() {
  test('each kind of method gets its own providers', () {
    expect(AttrPreset.of(SignInKind.oidc), [
      AttrPreset.entra,
      AttrPreset.google,
      AttrPreset.keycloak,
      AttrPreset.okta,
    ]);
    expect(AttrPreset.of(SignInKind.ldap), [
      AttrPreset.activeDirectory,
      AttrPreset.openLdap,
    ]);
  });

  test('names are WYRM names, unique, one photo at most', () {
    final name = RegExp(r'^[a-z][a-z0-9_]{0,31}$');
    for (final p in AttrPreset.values) {
      final names = [for (final r in p.rows) r.name];
      expect(names.every(name.hasMatch), isTrue, reason: '$p');
      expect(names.toSet().length, names.length, reason: '$p');
      expect(
        p.rows.where((r) => r.type == AttrType.image).length,
        lessThanOrEqualTo(1),
        reason: '$p',
      );
    }
    // a DN shows as the name of the person it names
    final manager = AttrPreset.activeDirectory.rows.firstWhere(
      (r) => r.name == 'manager',
    );
    expect(manager.transform, AttrTransform.rdn);
  });

  test('a preset adds its rows, keeps those there, and its source', () {
    const mine = AttrMapping(
      rows: [AttrRow(name: 'email', from: 'upn')],
      pictureHosts: ['img.corp'],
    );
    final m = AttrPreset.google.addTo(mine);
    // the admin's own row stays as it was
    expect(m.rows.first, const AttrRow(name: 'email', from: 'upn'));
    expect(m.rows.where((r) => r.name == 'email').length, 1);
    expect(m.rows.any((r) => r.name == 'domain' && r.from == 'hd'), isTrue);
    expect(m.pictureHosts, ['img.corp', 'lh3.googleusercontent.com']);
    // a method that mapped nothing takes the provider's source
    expect(AttrPreset.okta.addTo(null).from, AttrSource.userInfo);
    expect(AttrPreset.entra.addTo(null).from, AttrSource.idToken);
  });
}
