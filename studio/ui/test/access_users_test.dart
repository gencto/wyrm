import 'package:flutter_test/flutter_test.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';
import 'package:ui/pages/access_page.dart';

import 'frames/harness.dart';

/// Access › Users of a gateway with company sign-in (company-signin.md
/// §2, *Users tab*): where each account comes from, and a company account
/// without a password or roles to set here.
void main() {
  setUpAll(() => S.load(const Locale('en')));

  const local = UserRowVm(name: 'admin', roles: ['admin'], devices: 1);
  const company = UserRowVm(
    name: 'olena.k',
    roles: ['engineer'],
    source: 'Microsoft Entra ID',
  );

  Future<List<AccessPick>> show(WidgetTester t, UserRowVm picked) async {
    final picks = <AccessPick>[];
    t.view.physicalSize = const Size(2880, 2400);
    t.view.devicePixelRatio = 2;
    addTearDown(t.view.reset);
    await t.pumpWidget(
      frame(
        AccessPage(
          vm: AccessVm(
            site: 'plant',
            tab: AccessView.users,
            users: const [local, company],
            picked: PickedUserVm(user: picked),
          ),
          onTab: (_) {},
          onUser: (_) {},
          onAddUser: () {},
          onAddGrant: () {},
          onPick: picks.add,
          onSignIn: (_) {},
        ),
      ),
    );
    await t.pump(const Duration(seconds: 1));
    return picks;
  }

  testWidgets('the Source column names local and the company method', (
    t,
  ) async {
    await show(t, local);
    expect(find.text('Source'), findsWidgets);
    expect(find.text('local'), findsWidgets);
    expect(find.text('Microsoft Entra ID'), findsOneWidget);
    // a local account keeps its password and its roles
    expect(find.text('Set password'), findsOneWidget);
    expect(find.text('Roles by hand'), findsNothing);
  });

  testWidgets('a company account: roles by hand in Sign-in, no password', (
    t,
  ) async {
    final picks = await show(t, company);
    expect(find.text('Set password'), findsNothing);
    expect(find.text('Roles by hand'), findsOneWidget);
    await t.tap(find.text('Roles by hand'));
    expect(picks, [const ChangeUser(UserChange.check)]);
  });
}
