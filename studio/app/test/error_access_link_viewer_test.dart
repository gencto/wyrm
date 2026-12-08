import 'package:app/app.dart';
import 'package:app/common/app_store.dart';
import 'package:app/navigation/app_router.dart';
import 'package:async_redux/async_redux.dart';
import 'package:business/redux/app_state.dart';
import 'package:business/redux/system/actions/clear_conns_action.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:localization/localization.dart';
import 'package:wyrm_client/wyrm_client.dart';

import 'support/screen_app.dart';

/// *See my access* for a session that does not manage users (ADR 0062):
/// Access opens on "My access", and nothing of the gateway's users, grants
/// or audit is read, now or by the 10 s poll. One test, because the app's
/// router is built once per test file.
void main() {
  testWidgets('See my access opens My access and reads nothing', (t) async {
    final app = ScreenApp(config: false);
    await app.logIn(t);
    app.api.errors['$plant/sys ▸ clear_conns'] = WyrmException.of(
      Status.permissionDenied,
      'needs config on sys',
    );
    createAppRouter(app.store);
    NavigateAction.setNavigatorKey(appRouter.navigatorKey);
    await t.pumpWidget(
      StoreProvider<AppState>(
        store: app.store,
        child: AppStore(
          store: app.store,
          child: AppConnector(routerConfig: appRouter.config()),
        ),
      ),
    );
    await app.settle(t);
    await t.runAsync(() => app.store.dispatchAndWait(ClearConnsAction()));
    await app.settle(t);
    expect(find.text(S.current.errSeeAccess), findsOneWidget);

    app.api.calls.clear();
    await t.tap(find.text(S.current.errSeeAccess));
    await app.settle(t);
    expect(app.top, AccessRoute.name);
    expect(find.text(S.current.myAccessTitle), findsOneWidget);
    // past two ticks of the poll an admin's Access would run
    await t.pump(const Duration(seconds: 25));
    await app.settle(t);
    expect(app.session.usersRead, 0);
    expect(
      app.api.calls.where(
        (c) => c.key.startsWith('$plant/sys'),
      ),
      isEmpty,
      reason: 'no get_permissions, no audit tail',
    );
    await app.leave(t);
  });
}
