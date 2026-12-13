import 'package:app/connectors/access_page_connector.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';
import 'package:models/access_tab.dart';
import 'package:ui/buttons/button.dart';
import 'package:ui/pages/access_page.dart';
import 'package:wyrm_client/wyrm_client.dart';

import 'support/access_fixture.dart';
import 'support/screen_app.dart';

/// Access › Sign-in as the store makes it (company-signin.md §2): every
/// word of the tab in English and Ukrainian, and what each control does to
/// the gateway's methods, local accounts, requests and people — read from
/// the fake gateway (`FakeSignIn`) and the state, not from which actions
/// ran.
void main() {
  final words = ScreenWords('access_sign_in');

  const entra = SignInMethodRecord.oidc(
    id: 'entra',
    label: 'Entra ID',
    icon: SignInIcon.microsoft,
    issuer: 'https://login.example/tenant/v2.0',
    clientId: 'studio-plant',
    scopes: ['openid', 'profile'],
    secretSet: true,
    redirectUri: 'https://plant.example:8445/api/sso/entra/callback',
    keys: 3,
    roleMap: [
      RoleMapRow(group: 'OT-Engineers', role: 'engineer'),
      RoleMapRow(group: 'OT-Admins', role: 'admin'),
    ],
  );
  const corp = SignInMethodRecord.ldap(
    id: 'corp',
    label: 'CORP',
    urls: ['ldaps://dc1.corp.example', 'ldaps://dc2.corp.example'],
    bindDn: 'cn=wyrm,ou=svc,dc=corp,dc=example',
    userBase: 'ou=people,dc=corp,dc=example',
    secretSet: true,
    roleMap: [RoleMapRow(group: 'Maintenance', role: 'operator')],
  );

  AccessRequest ask(String id, String user, {String? source}) => AccessRequest(
    id: id,
    user: user,
    message: 'Commissioning line 2 this week.',
    // five minutes before the test: `5 min ago`, whenever it runs
    at: DateTime.now().millisecondsSinceEpoch ~/ 1000 - 300,
    state: AccessRequestState.open,
    source: source,
    groups: const ['All-Staff'],
  );

  Future<ScreenApp> shown(
    WidgetTester t, {
    bool config = true,
    bool ldap = true,
    Locale locale = const Locale('en'),
  }) async {
    final app = ScreenApp(config: config);
    accessBroker(app);
    final gw = app.session.signIn;
    gw.methods['entra'] = entra;
    if (ldap) {
      gw.methods['corp'] = corp;
    }
    gw.requests_.add(ask('r1', 'olena.k', source: 'entra'));
    gw.people['olena.k'] = const GatewayUserDetail(
      name: 'olena.k',
      roles: ['engineer', 'operator'],
      source: 'entra',
      sourceLabel: 'Entra ID',
      sourceKind: SignInKind.oidc,
      groups: ['OT-Engineers', 'All-Staff'],
      groupRoles: ['engineer'],
      // noon UTC of 5 Feb 1971: the same day in every time zone
      byHand: [HandRole(role: 'operator', by: 'admin', at: 34603200)],
    );
    await app.logIn(t);
    await app.pump(t, const AccessPageConnector(), locale: locale);
    return app;
  }

  List<String> on(WidgetTester t, ScreenApp app) =>
      app.words(t, find.byType(AccessPage));

  Finder onPage(String text) =>
      find.descendant(of: find.byType(AccessPage), matching: find.text(text));

  Future<void> tap(WidgetTester t, ScreenApp app, Finder f) async {
    await t.ensureVisible(f.first);
    await t.tap(f.first);
    await app.settle(t);
  }

  Future<void> open(WidgetTester t, ScreenApp app) =>
      tap(t, app, onPage('Sign-in'));

  final inDialog = find.descendant(
    of: find.byType(Dialog),
    matching: find.byType(Button),
  );

  Future<void> type(WidgetTester t, int field, String text) async {
    await t.enterText(
      find
          .descendant(of: find.byType(Dialog), matching: find.byType(TextField))
          .at(field),
      text,
    );
    await t.pump();
  }

  Future<void> choose(
    WidgetTester t,
    ScreenApp app,
    String field,
    String choice,
  ) async {
    await tap(t, app, find.byKey(ValueKey('$field/choice')));
    await tap(t, app, find.text(choice).last);
  }

  FakeSignIn gw(ScreenApp app) => app.session.signIn;

  group('every word', () {
    testWidgets('the tab', (t) async {
      final app = await shown(t);
      await open(t, app);
      words.check('sign-in', on(t, app));
      await app.leave(t);
    });
    testWidgets('an OpenID Connect method open', (t) async {
      final app = await shown(t);
      await open(t, app);
      await tap(t, app, onPage('Entra ID'));
      words.check('oidc', on(t, app));
      await app.leave(t);
    });
    testWidgets('an LDAP method open', (t) async {
      final app = await shown(t);
      await open(t, app);
      await tap(t, app, onPage('CORP'));
      words.check('ldap', on(t, app));
      await app.leave(t);
    });
    // ADR 0062: My access, and nothing of the gateway's users is read
    testWidgets('without config on sys', (t) async {
      final app = await shown(t, config: false);
      words.check('no config', on(t, app));
      expect(gw(app).calls, isEmpty, reason: 'only administrators read it');
      await app.leave(t);
    });
    testWidgets('in Ukrainian', (t) async {
      final app = await shown(t, locale: const Locale('uk'));
      await tap(t, app, onPage('Вхід'));
      await tap(t, app, onPage('CORP'));
      words.check('uk', on(t, app));
      await app.leave(t);
      await S.load(const Locale('en'));
    });
  });

  testWidgets('the tab reads the methods and the requests as it opens', (
    t,
  ) async {
    final app = await shown(t);
    expect(gw(app).calls, isEmpty);
    await open(t, app);
    expect(app.store.state.access.tab, AccessTab.signIn);
    expect(gw(app).calls, containsAll(['settings', 'requests']));
    expect(app.store.state.signInAdmin.methods.length, 2);
    expect(onPage('Access requests · 1'), findsOneWidget);
    await app.leave(t);
  });

  testWidgets('Add OpenID Connect saves the method with its secret', (t) async {
    final app = await shown(t);
    await open(t, app);
    await tap(t, app, onPage('Add OpenID Connect'));
    words.check('add oidc dialog', app.words(t, find.byType(Dialog)));
    await type(t, 0, 'okta');
    await type(t, 1, 'Okta');
    await type(t, 2, 'https://okta.example');
    await type(t, 3, 'studio');
    await type(t, 4, ' s3 cret ');
    await tap(t, app, inDialog.last);
    expect(find.byType(Dialog), findsNothing);
    final m = gw(app).methods['okta']! as OidcMethodRecord;
    expect(m.label, 'Okta');
    expect(m.issuer, 'https://okta.example');
    expect(m.clientId, 'studio');
    expect(m.scopes, ['openid', 'profile', 'email']);
    expect(m.recheckH, 4);
    // a secret goes as typed, and only to the gateway
    expect(gw(app).secrets['okta'], ' s3 cret ');
    expect(app.store.state.signInAdmin.selected, 'okta');
    await app.leave(t);
  });

  testWidgets('Add LDAP saves every row', (t) async {
    final app = await shown(t, ldap: false);
    await open(t, app);
    await tap(t, app, onPage('Add LDAP'));
    words.check('add ldap dialog', app.words(t, find.byType(Dialog)));
    await type(t, 0, 'corp');
    await type(t, 1, 'CORP');
    await type(t, 2, 'ldaps://dc1.corp.example\nldaps://dc2.corp.example');
    // 3 is the CA
    await type(t, 4, 'cn=wyrm,dc=corp');
    await type(t, 5, 'pw');
    await type(t, 6, 'ou=people,dc=corp');
    await tap(t, app, inDialog.last);
    expect(find.byType(Dialog), findsNothing);
    final m = gw(app).methods['corp']! as LdapMethodRecord;
    expect(m.urls, ['ldaps://dc1.corp.example', 'ldaps://dc2.corp.example']);
    expect(m.tls, LdapTls.ldaps);
    expect(m.bindDn, 'cn=wyrm,dc=corp');
    expect(m.userBase, 'ou=people,dc=corp');
    expect(m.nested, isTrue);
    expect(gw(app).secrets['corp'], 'pw');
    await app.leave(t);
  });

  testWidgets('Edit, Replace the secret, Copy, Remove', (t) async {
    final app = await shown(t);
    await open(t, app);
    await tap(t, app, onPage('Entra ID'));

    await tap(t, app, onPage('Edit the method'));
    await type(t, 0, 'Microsoft');
    await tap(t, app, inDialog.last);
    expect(find.byType(Dialog), findsNothing);
    expect(gw(app).methods['entra']!.label, 'Microsoft');
    expect(gw(app).methods['entra']!.roleMap, entra.roleMap);
    expect(gw(app).secrets.containsKey('entra'), isFalse, reason: 'kept');

    await tap(t, app, onPage('Replace the client secret'));
    await type(t, 0, 'new');
    await tap(t, app, inDialog.last);
    expect(gw(app).secrets['entra'], 'new');
    expect(gw(app).methods['entra']!.label, 'Microsoft');

    await tap(t, app, onPage('Copy the redirect URI'));
    expect(app.clipboard, 'https://plant.example:8445/api/sso/entra/callback');

    await tap(t, app, onPage('Remove the method'));
    words.check('remove dialog', app.words(t, find.byType(Dialog)));
    await tap(t, app, inDialog.last);
    expect(gw(app).methods.keys, ['corp']);
    expect(app.store.state.signInAdmin.selected, isNull);
    await app.leave(t);
  });

  testWidgets('Turn the method off, after a confirmation, and on again', (
    t,
  ) async {
    final app = await shown(t);
    await open(t, app);
    await tap(t, app, onPage('Entra ID'));

    await tap(t, app, onPage('Turn the method off'));
    words.check('turn off dialog', app.words(t, find.byType(Dialog)));
    await tap(t, app, inDialog.first);
    expect(gw(app).methods['entra']!.enabled, isTrue, reason: 'cancelled');

    await tap(t, app, onPage('Turn the method off'));
    await tap(t, app, inDialog.last);
    expect(find.byType(Dialog), findsNothing);
    expect(gw(app).methods['entra']!.enabled, isFalse);
    expect(gw(app).methods['entra']!.roleMap, entra.roleMap, reason: 'kept');
    expect(gw(app).secrets.containsKey('entra'), isFalse, reason: 'kept');
    words.check('off', on(t, app));

    await tap(t, app, onPage('Turn the method on'));
    expect(find.byType(Dialog), findsNothing, reason: 'on asks nothing');
    expect(gw(app).methods['entra']!.enabled, isTrue);
    await app.leave(t);
  });

  testWidgets('Map a group, change its role, take the row out', (t) async {
    final app = await shown(t);
    await open(t, app);
    await tap(t, app, onPage('CORP'));

    await tap(t, app, onPage('Map a group'));
    await type(t, 0, 'Boilers');
    await choose(t, app, 'role', 'operator');
    await tap(t, app, inDialog.last);
    expect(gw(app).methods['corp']!.roleMap, const [
      RoleMapRow(group: 'Maintenance', role: 'operator'),
      RoleMapRow(group: 'Boilers', role: 'operator'),
    ]);

    await tap(t, app, onPage('Boilers → operator'));
    await choose(t, app, 'role', 'admin');
    await tap(t, app, inDialog.last);
    expect(
      gw(app).methods['corp']!.roleMap.last,
      const RoleMapRow(group: 'Boilers', role: 'admin'),
    );
    // a role that reaches sys says so
    expect(onPage('reaches sys'), findsOneWidget);

    await tap(t, app, onPage('Boilers → admin'));
    await choose(t, app, 'role', 'no role (remove the row)');
    await tap(t, app, inDialog.last);
    expect(gw(app).methods['corp']!.roleMap, corp.roleMap);
    await app.leave(t);
  });

  testWidgets('attributes: suggest, add, the source, remove (ADR 0061)', (
    t,
  ) async {
    final app = await shown(t);
    await open(t, app);

    await tap(t, app, onPage('Entra ID'));

    // OIDC: the rows of a provider, then a row of one's own
    await tap(t, app, onPage('Suggest for a provider'));
    await choose(t, app, 'attrPreset', 'Okta');
    await tap(t, app, inDialog.last);
    var a = gw(app).methods['entra']!.attributes!;
    expect(a.from, AttrSource.userInfo, reason: 'an Okta org server');
    expect(a.rows.first, const AttrRow(name: 'display_name', from: 'name'));
    expect(a.rows.length, 6);

    await tap(t, app, onPage('Add an attribute'));
    await type(t, 0, 'country');
    await type(t, 1, 'address');
    await type(t, 2, 'country');
    await tap(t, app, inDialog.last);
    a = gw(app).methods['entra']!.attributes!;
    expect(
      a.rows.last,
      const AttrRow(name: 'country', from: 'address', field: 'country'),
    );

    await tap(t, app, onPage('Where attributes come from'));
    await choose(t, app, 'attrSource', 'ID token');
    await type(t, 0, 'lh3.googleusercontent.com');
    await tap(t, app, inDialog.last);
    a = gw(app).methods['entra']!.attributes!;
    expect(a.from, AttrSource.idToken);
    expect(a.pictureHosts, ['lh3.googleusercontent.com']);

    // a row goes once confirmed; the last row gone is no mapping at all
    await tap(t, app, onPage('country ← address.country'));
    await tap(t, app, inDialog.last);
    expect(
      gw(app).methods['entra']!.attributes!.rows.map((r) => r.name),
      isNot(contains('country')),
    );

    // LDAP: Active Directory's rows, a DN shown by its first part
    await tap(t, app, onPage('CORP'));
    await tap(t, app, onPage('Suggest for a provider'));
    await tap(t, app, inDialog.last);
    final ad = gw(app).methods['corp']!.attributes!;
    expect(
      ad.rows.firstWhere((r) => r.name == 'manager').transform,
      AttrTransform.rdn,
    );
    expect(
      ad.rows.where((r) => r.type == AttrType.image).single.from,
      'thumbnailPhoto',
    );
    // an LDAP method reads its entry: no choice of source
    expect(onPage('Where attributes come from'), findsNothing);
    await app.leave(t);
  });

  testWidgets('Test the connection of an OIDC method: steps, then amber', (
    t,
  ) async {
    final app = await shown(t);
    gw(app).testResult = const SignInTestResult(
      steps: [
        SignInTestStep(
          kind: SignInStepKind.discovery,
          name: 'discovery',
          state: SignInStepState.ok,
          ms: 120,
        ),
        SignInTestStep(
          kind: SignInStepKind.keys,
          name: 'keys',
          state: SignInStepState.ok,
          ms: 40,
        ),
        SignInTestStep(
          kind: SignInStepKind.clientSecret,
          name: 'client_secret',
          state: SignInStepState.pending,
        ),
      ],
    );
    await open(t, app);
    await tap(t, app, onPage('Entra ID'));
    await tap(t, app, onPage('Test the connection'));
    expect(gw(app).calls, contains('test entra'));
    expect(onPage('Test of Entra ID'), findsOneWidget);
    expect(onPage('Discovery · 120 ms'), findsOneWidget);
    expect(
      onPage('2 of 3 checked · finish with a real sign-in'),
      findsOneWidget,
    );
    // in the card and in the inspector
    expect(onPage('Sign in as you to test'), findsNWidgets(2));
    await app.leave(t);
  });

  testWidgets('Test with a user of an LDAP method: who would get what', (
    t,
  ) async {
    final app = await shown(t);
    gw(app).testResult = const SignInTestResult(
      steps: [
        SignInTestStep(
          kind: SignInStepKind.find,
          name: 'find',
          state: SignInStepState.ok,
          ms: 9,
        ),
      ],
      found: SignInTestFound(
        name: 'olena.k',
        dn: 'cn=olena',
        groups: ['Maintenance'],
        roles: ['operator'],
      ),
    );
    await open(t, app);
    await tap(t, app, onPage('CORP'));
    await tap(t, app, onPage('Test with a user'));
    await type(t, 0, 'olena.k');
    await tap(t, app, inDialog.last);
    expect(find.byType(Dialog), findsNothing);
    expect(gw(app).calls, contains('test corp as olena.k'));
    expect(onPage('olena.k would get operator'), findsOneWidget);
    expect(onPage('Sign in as you to test'), findsNothing);
    await app.leave(t);
  });

  testWidgets('Local accounts: a card sets the mode', (t) async {
    final app = await shown(t);
    await open(t, app);
    await tap(t, app, onPage('Nobody'));
    expect(gw(app).local, LocalMode.off);
    expect(app.store.state.signInAdmin.local, LocalMode.off);
    await tap(t, app, onPage('Everyone with a local account'));
    expect(gw(app).local, LocalMode.on);
    await app.leave(t);
  });

  testWidgets('Nobody is refused while no LDAP method exists', (t) async {
    final app = await shown(t, ldap: false);
    await open(t, app);
    expect(
      find.textContaining('Add an LDAP method first'),
      findsOneWidget,
    );
    await tap(t, app, onPage('Nobody'));
    expect(gw(app).local, isNull);
    await app.leave(t);
  });

  testWidgets('a request is given a role, another declined', (t) async {
    final app = await shown(t);
    gw(app).requests_.add(ask('r2', 's.petrenko'));
    await open(t, app);
    expect(onPage('Access requests · 2'), findsOneWidget);

    await tap(t, app, onPage('Give the role'));
    final give = gw(app).calls.where((c) => c.startsWith('give')).single;
    // the role that does not reach sys, for 7 days from now
    expect(give, startsWith('give r1 operator until '));
    final until = int.parse(give.split(' ').last);
    final week = DateTime.now().millisecondsSinceEpoch ~/ 1000 + 7 * 86400;
    expect((until - week).abs(), lessThan(120));
    expect(onPage('olena.k'), findsNothing);

    await tap(t, app, onPage('Decline'));
    expect(gw(app).calls, contains('decline r2'));
    expect(onPage('Nobody asks for access.'), findsOneWidget);
    await app.leave(t);
  });

  testWidgets('Check a person, a role by hand, Sign out everywhere', (t) async {
    final app = await shown(t);
    await open(t, app);
    final name = find.descendant(
      of: find.byType(AccessPage),
      matching: find.byType(TextField),
    );
    await t.ensureVisible(name);
    await t.enterText(name, 'olena.k');
    await t.pump();
    await tap(t, app, onPage('Check'));
    expect(gw(app).calls, contains('user olena.k'));
    words.check('person', on(t, app));

    await tap(t, app, onPage('Add a role by hand'));
    await choose(t, app, 'role', 'admin');
    await tap(t, app, inDialog.last);
    expect(gw(app).calls, contains('hand olena.k +admin'));
    expect(gw(app).people['olena.k']!.byHand.last.until, isNull);

    await tap(t, app, onPage('Remove operator'));
    expect(gw(app).calls, contains('hand olena.k -operator'));

    await tap(t, app, onPage('Sign out everywhere'));
    await tap(t, app, inDialog.last);
    expect(gw(app).calls, contains('sign-out olena.k'));
    await app.leave(t);
  });
}
