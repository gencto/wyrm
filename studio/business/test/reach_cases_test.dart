// ADR 0062: Studio's reach for a gateway without `reach` against the
// gateway's own answers (the shared cases of
// crates/wyrm-gateway/tests/fixtures/reach_cases.json), the downstream
// rewrite of levelOn, and the rail of the default roles.

import 'dart:convert';
import 'dart:io';

import 'package:business/wyrm/rights.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:models/grant.dart';
import 'package:models/workspace.dart';
import 'package:wyrm_client/wyrm_client.dart' hide Grant;

Perm _perm(Object? v) => Perm.fromWire(v! as String)!;

void main() {
  final doc = jsonDecode(
    File(
      '../../crates/wyrm-gateway/tests/fixtures/reach_cases.json',
    ).readAsStringSync(),
  ) as Map<String, Object?>;
  final site = doc['site']! as String;

  test('the fallback answers `any` as the gateway does, `all` never above', () {
    for (final c in (doc['cases']! as List).cast<Map<String, Object?>>()) {
      final name = c['name'];
      final grants = [
        for (final g in (c['grants']! as List).cast<List<Object?>>())
          Grant(key: g[0]! as String, level: _perm(g[1])),
      ];
      final max = c.containsKey('max')
          ? _perm(c['max'])
          : grants.map((g) => g.level).fold(Perm.none, (a, b) => b > a ? b : a);
      final got = reachOfGrants(grants, max, site);
      final want = (c['reach']! as Map).cast<String, List<Object?>>();
      for (final s in SiteSection.values) {
        final w = want[s.wire];
        final any = w == null ? Perm.none : _perm(w[0]);
        final all = w == null ? Perm.none : _perm(w[1]);
        expect(got.of(s).any, any, reason: '$name: ${s.wire} any');
        expect(got.of(s).all <= all, isTrue, reason: '$name: ${s.wire} all');
      }
    }
  });

  test('no max (the identity not read) reaches nothing', () {
    final r = reachOfGrants(
      [
        const Grant(key: 'wy/**', level: Perm.config),
      ],
      null,
      's',
    );
    expect(r.reaches(SiteSection.downstream, Perm.list), isFalse);
  });

  test('a key of a downstream site is checked as the home site', () {
    const down = ['edge'];
    expect(
      asOwn('wy/edge/downstream/m/p', home: 'plant', downstream: down),
      'wy/plant/downstream/m/p',
    );
    expect(asOwn('wy/edge', home: 'plant', downstream: down), 'wy/plant');
    // an upstream or unknown site stays as it is
    expect(
      asOwn('wy/central/sys', home: 'plant', downstream: down),
      'wy/central/sys',
    );
    expect(
      asOwn('wy/plant/sys', home: 'plant', downstream: down),
      'wy/plant/sys',
    );
  });

  test('the rail of the default roles', () {
    SessionReach of(List<(String, Perm)> grants) => reachOfGrants(
      [for (final (k, p) in grants) Grant(key: k, level: p)],
      Perm.config,
      's',
    );
    List<Workspace> rail(SessionReach r) => [
      for (final w in Workspace.values)
        if (shows(w, r)) w,
    ];
    final viewer = of([
      ('wy/s/downstream/**', Perm.read),
      ('wy/s/storage/**', Perm.read),
    ]);
    final operator = of([
      ('wy/s/downstream/**', Perm.write),
      ('wy/s/dataflows/**', Perm.read),
      ('wy/s/storage/**', Perm.write),
    ]);
    final engineer = of([
      ('wy/s/downstream/**', Perm.config),
      ('wy/s/dataflows/**', Perm.config),
      ('wy/s/storage/**', Perm.config),
    ]);
    final admin = of([('wy/**', Perm.config)]);
    const always = [
      Workspace.explorer,
      Workspace.views,
      Workspace.history,
      Workspace.access,
    ];
    expect(rail(viewer), always);
    expect(rail(operator), [
      Workspace.explorer,
      Workspace.flows,
      Workspace.views,
      Workspace.history,
      Workspace.access,
    ]);
    expect(rail(engineer), rail(operator), reason: 'no sys for an engineer');
    expect(rail(admin), Workspace.values);
  });
}
