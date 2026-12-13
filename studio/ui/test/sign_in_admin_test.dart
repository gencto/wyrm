import 'package:flutter_test/flutter_test.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';
import 'package:ui/buttons/button.dart';
import 'package:ui/containers/access_request_card.dart';
import 'package:ui/containers/choice_card.dart';
import 'package:ui/containers/identity_attrs.dart';
import 'package:ui/containers/sign_in_admin.dart';

import 'frames/harness.dart';
import 'frames/sign_in_admin.dart';

/// Access › Sign-in (company-signin.md §2): each board drawn from the
/// typed values and read back as the administrator reads it, and what
/// each control asks for.
void main() {
  setUpAll(() => S.load(const Locale('en')));

  Future<SignInAdminTaps> show(
    WidgetTester tester,
    SignInAdminFrame board, {
    bool directory = true,
    bool answered = false,
    bool busy = false,
    bool locked = false,
  }) async {
    final taps = SignInAdminTaps();
    tester.view.physicalSize = const Size(2880, 5200);
    tester.view.devicePixelRatio = 2;
    addTearDown(tester.view.reset);
    await tester.pumpWidget(
      frame(
        signInAdmin(
          board,
          taps: taps,
          directory: directory,
          answered: answered,
          busy: busy,
          locked: locked,
        ),
      ),
    );
    await tester.pump(const Duration(seconds: 1));
    return taps;
  }

  Future<void> press(WidgetTester t, String text) async {
    await t.ensureVisible(find.text(text).first);
    await t.tap(find.text(text).first);
    await t.pump();
  }

  testWidgets('SignInMethods: the list, the open method, its test', (t) async {
    final taps = await show(t, .methods);

    expect(find.text('Sign-in'), findsOneWidget);
    expect(find.text('OIDC'), findsOneWidget);
    expect(find.text('LDAP'), findsOneWidget);
    expect(find.text('set 3 Dec'), findsWidgets);
    // the inspector of the open method: every row the gateway stores
    expect(find.text('OPENID CONNECT'), findsOneWidget);
    expect(
      find.textContaining('https://login.microsoftonline.com/9f2c/v2.0'),
      findsOneWidget,
    );
    expect(find.textContaining('· 3 signing keys'), findsOneWidget);
    expect(find.text('5b1e-studio-plant'), findsOneWidget);
    expect(
      find.text('https://plant.example:8445/api/sso/entra/callback'),
      findsOneWidget,
    );
    expect(find.text('openid profile email'), findsOneWidget);
    expect(
      find.text('name: preferred_username · groups: groups'),
      findsOneWidget,
    );
    expect(
      find.text('every 4 h · sign in again every 30 days'),
      findsOneWidget,
    );
    expect(find.text('OT-Admins → admin'), findsOneWidget);
    expect(find.text('reaches sys'), findsOneWidget);
    // the test: its steps with their time, amber until a real sign-in
    expect(find.text('Test of Entra ID'), findsOneWidget);
    expect(find.text('Discovery · 212 ms'), findsOneWidget);
    expect(find.text('Client secret'), findsWidgets);
    expect(
      find.text('3 of 4 checked · finish with a real sign-in'),
      findsOneWidget,
    );

    await press(t, 'CORP');
    await press(t, 'Add LDAP');
    await press(t, 'Replace the client secret');
    await press(t, 'Copy the redirect URI');
    await press(t, 'Test the connection');
    await press(t, 'Sign in as you to test');
    await press(t, 'OT-Admins → admin');
    await press(t, 'Map a group');
    await press(t, 'Remove the method');
    expect(taps.picks, const [
      PickMethod('corp'),
      AddMethod(CompanyMethodKind.ldap),
      DoMethod(MethodDeed.replaceSecret),
      DoMethod(MethodDeed.copyRedirect),
      DoMethod(MethodDeed.test),
      DoMethod(MethodDeed.testAsYou),
      ChangeMap(2),
      DoMethod(MethodDeed.mapGroup),
      DoMethod(MethodDeed.remove),
    ]);
  });

  testWidgets('SignInMethods: Check a person', (t) async {
    final taps = await show(t, .methods);

    expect(find.text('Entra ID'), findsWidgets);
    expect(find.text('OT-Engineers, All-Staff'), findsOneWidget);
    expect(
      find.text('operator-line2 · by admin, 3 Dec · no end'),
      findsOneWidget,
    );
    expect(find.text('engineer, operator-line2'), findsOneWidget);

    await press(t, 'Add a role by hand');
    await press(t, 'Remove operator-line2');
    await press(t, 'Sign out everywhere');
    await t.enterText(find.byType(TextField), ' taras ');
    await t.pump();
    await press(t, 'Check');
    expect(taps.picks, const [
      DoPerson(PersonDeed.addRole),
      DropHandRole('operator-line2'),
      DoPerson(PersonDeed.signOut),
      CheckPerson('taras'),
    ]);
  });

  testWidgets('attributes: the mapping, the test, the person (ADR 0061)', (
    t,
  ) async {
    final taps = SignInAdminTaps();
    t.view.physicalSize = const Size(2880, 6400);
    t.view.devicePixelRatio = 2;
    addTearDown(t.view.reset);
    await t.pumpWidget(frame(signInAdmin(.methods, taps: taps, attrs: true)));
    await t.pump(const Duration(seconds: 1));

    // the inspector: the rows, where they come from, the picture hosts
    expect(find.text('display_name ← name'), findsOneWidget);
    expect(find.text('country ← address.country'), findsOneWidget);
    expect(find.text('photo · Remove'), findsOneWidget);
    expect(find.textContaining('4 mapped · from ID token'), findsOneWidget);
    expect(find.textContaining('kept in memory only'), findsWidgets);
    expect(find.text('lh3.googleusercontent.com'), findsOneWidget);
    // the test: the mapped rows with a value or a problem, and the claims
    expect(find.text('Attributes as mapped'), findsOneWidget);
    expect(find.text('Claims of the ID token'), findsOneWidget);
    expect(find.text('picture host not listed'), findsOneWidget);
    expect(find.text('not there'), findsOneWidget);
    // Check a person: the attributes the gateway holds, a photo, the time
    expect(find.text('Packaging'), findsOneWidget);
    expect(find.text('Line 2, Night shift'), findsOneWidget);
    expect(find.text('yes'), findsOneWidget);
    expect(find.byType(Image), findsOneWidget);
    expect(find.textContaining('From Entra ID, read'), findsOneWidget);

    await press(t, 'country ← address.country');
    await press(t, 'Add an attribute');
    await press(t, 'Suggest for a provider');
    await press(t, 'Where attributes come from');
    expect(taps.picks, const [
      ChangeAttr(2),
      DoMethod(MethodDeed.mapAttribute),
      DoMethod(MethodDeed.suggestAttributes),
      DoMethod(MethodDeed.attributeSource),
    ]);
  });

  testWidgets('attributes: an LDAP test names what the entry holds', (t) async {
    t.view.physicalSize = const Size(2880, 6400);
    t.view.devicePixelRatio = 2;
    addTearDown(t.view.reset);
    await t.pumpWidget(frame(signInAdmin(.ldap, attrs: true)));
    await t.pump(const Duration(seconds: 1));
    expect(find.text('Attributes on the entry'), findsOneWidget);
    expect(find.textContaining('displayName, mail'), findsOneWidget);
    expect(find.text('manager ← manager'), findsOneWidget);
    expect(find.text('Taras Bondar'), findsOneWidget);
    // an LDAP method reads its own entry: no choice of source
    expect(find.text('Where attributes come from'), findsNothing);
  });

  testWidgets('attributes that could not be read again say so', (t) async {
    await t.pumpWidget(
      frame(
        IdentityAttrs(vm: olenaAttrs(standing: AttrStanding.stale)),
      ),
    );
    await t.pump(const Duration(seconds: 1));
    expect(
      find.text('The last read failed: these values are from the time below.'),
      findsOneWidget,
    );
  });

  testWidgets('SignInLdap: the directory rows, who would get what', (t) async {
    await show(t, .ldap);

    expect(
      find.text('ldaps://dc1.corp.example\nldaps://dc2.corp.example'),
      findsOneWidget,
    );
    expect(find.text('LDAPS'), findsOneWidget);
    expect(find.text('its own CA is pinned'), findsOneWidget);
    expect(
      find.text('cn=wyrm-plant,ou=service,dc=corp,dc=example'),
      findsOneWidget,
    );
    expect(find.text('ou=people,dc=corp,dc=example'), findsOneWidget);
    expect(
      find.text("the gateway's default (short name or name@domain)"),
      findsOneWidget,
    );
    expect(
      find.text('from memberOf of the person · nested groups too'),
      findsOneWidget,
    );
    expect(
      find.text('5 s per server · sign in again every 30 days'),
      findsOneWidget,
    );
    expect(find.text('Test with a user'), findsOneWidget);
    expect(find.text('Connect · 18 ms'), findsOneWidget);
    expect(find.text('olena.k would get engineer'), findsOneWidget);
    // a directory signs nobody in in the browser
    expect(find.text('Sign in as you to test'), findsNothing);
  });

  testWidgets('SignInLocal: three cards; Nobody needs a directory', (t) async {
    final taps = await show(t, .local);
    ChoiceCardVm<LocalChoice> card(LocalChoice id) => t
        .widgetList<ChoiceCard<LocalChoice>>(
          find.byType(ChoiceCard<LocalChoice>),
        )
        .firstWhere((c) => c.vm.id == id)
        .vm;

    expect(card(.adminsOnly).selected, isTrue);
    expect(card(.nobody).refused, isNull);
    expect(card(.nobody).note, contains('CORP answers on the plant network'));
    await press(t, 'Nobody');
    await press(t, 'Everyone with a local account');
    // the one already chosen asks for nothing
    await press(t, 'Administrators only (default with a company method)');
    expect(taps.picks, const [
      SetLocal(LocalChoice.nobody),
      SetLocal(LocalChoice.everyone),
    ]);

    final none = await show(t, .local, directory: false);
    expect(card(.nobody).refused, startsWith('Add an LDAP method first'));
    await press(t, 'Nobody');
    expect(none.picks, isEmpty);
  });

  testWidgets('SignInRequests: a card per request, the answered one folded', (
    t,
  ) async {
    final taps = await show(t, .requests, answered: true);

    expect(find.text('Access requests · 1'), findsOneWidget);
    expect(
      find.text('✓ Given operator (no end) by admin · they are in'),
      findsOneWidget,
    );
    expect(find.text('s.petrenko'), findsOneWidget);
    expect(find.text('CORP · groups All-Staff, Maintenance'), findsOneWidget);
    expect(
      find.text(
        '“I service the boilers on Thursdays and need to read their alarms.”',
      ),
      findsOneWidget,
    );
    expect(find.textContaining('A role given here is added by hand'), findsOne);
    // one open card: its buttons
    expect(find.text('Give the role'), findsOneWidget);

    await press(t, 'Give the role');
    await press(t, 'Decline');
    expect(taps.picks, const [
      // the last role that does not reach sys, for a week
      GiveRequest(GiveRole('r2', 'viewer', GiveFor.week)),
      DeclineRequest('r2'),
    ]);
  });

  testWidgets('a change on its way holds every control', (t) async {
    final taps = await show(t, .requests, busy: true);
    await press(t, 'Give the role');
    await press(t, 'Nobody');
    expect(taps.picks, isEmpty);
    expect(
      t.widget<Button>(find.widgetWithText(Button, 'Add LDAP')).onPressed,
      isNull,
    );
  });

  testWidgets('not an administrator: nothing but the reason', (t) async {
    await show(t, .methods, locked: true);
    expect(
      find.text("Sign-in is managed by the gateway's administrators."),
      findsOneWidget,
    );
    expect(find.text('Sign-in methods'), findsNothing);
    expect(find.text('OPENID CONNECT'), findsNothing);
  });
}
