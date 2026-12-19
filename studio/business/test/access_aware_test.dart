// ADR 0062: a session asks only for what its role reaches. A viewer logs
// in, every workspace's show action runs, Explorer selects twenty nodes and
// the traffic ticks: no request reaches `sys`, `dataflows` or `upstream`.
// The same with the gateway's own `reach` and with Studio's fallback for an
// older gateway. A document of the `me` stream with new rights shows at
// once and asks refused keys again.

import 'package:async_redux/async_redux.dart';
import 'package:business/redux/access/actions/show_access_action.dart';
import 'package:business/redux/app_state.dart';
import 'package:business/redux/assistant/actions/show_assistant_action.dart';
import 'package:business/redux/flows/actions/follow_flows_action.dart';
import 'package:business/redux/historian/actions/show_history_action.dart';
import 'package:business/redux/links/actions/show_links_action.dart';
import 'package:business/redux/login/actions/log_in_action.dart';
import 'package:business/redux/login/actions/open_tree_action.dart';
import 'package:business/redux/login/actions/set_gateway_action.dart';
import 'package:business/redux/login/actions/set_password_action.dart';
import 'package:business/redux/login/actions/set_user_action.dart';
import 'package:business/redux/nodes/actions/select_node_action.dart';
import 'package:business/redux/nodes/actions/show_explorer_action.dart';
import 'package:business/redux/peers/actions/show_sites_action.dart';
import 'package:business/redux/site/actions/apply_identity_action.dart';
import 'package:business/redux/system/actions/sample_traffic_action.dart';
import 'package:business/redux/system/actions/show_system_action.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:models/notice_kind.dart';
import 'package:models/preload_step.dart';
import 'package:models/workspace.dart';
import 'package:wyrm_client/wyrm_client.dart';

import 'support/fake_wyrm.dart';

const _root = 'wy/plant';

GatewayIdentity _viewer({bool reach = true}) {
  final who = identityOf(
    subject: 'user:vera',
    site: 'plant',
    roles: const ['viewer'],
    max: 'read',
    grants: const [
      ('$_root/downstream/**', 'read'),
      ('$_root/storage/**', 'read'),
    ],
  );
  if (!reach) {
    return who;
  }
  const read = SectionReach(any: Perm.read, all: Perm.read);
  return who.copyWith(
    admin: false,
    reach: const SessionReach(
      sections: {SiteSection.downstream: read, SiteSection.storage: read},
    ),
  );
}

Future<(Store<AppState>, FakeWyrmApi)> _logIn(GatewayIdentity who) async {
  final login = FakeLogin(session: FakeSession(who: who));
  final s = fakeStore(login: login);
  await s.dispatchAndWait(SetGatewayAction('http://g'));
  await s.dispatchAndWait(SetUserAction('vera'));
  await s.dispatchAndWait(SetPasswordAction('pw'));
  await s.dispatchAndWait(LogInAction());
  final api = login.session.api;
  for (var i = 0; i < 20; i++) {
    api.children_['$_root/downstream/mock/g$i'] = [];
  }
  return (s, api);
}

/// The calls that reach outside a viewer's reach.
List<Call> _outside(FakeWyrmApi api) => [
  for (final c in api.calls)
    if (const ['sys', 'dataflows', 'upstream', 'pub'].any(
      (s) => c.key.startsWith('$_root/$s'),
    ))
      c,
];

void main() {
  for (final reach in [true, false]) {
    test('a viewer asks for nothing outside its reach '
        '(${reach ? "the gateway's reach" : 'an older gateway'})', () async {
      final (s, api) = await _logIn(_viewer(reach: reach));
      await s.dispatchAndWait(
        OpenTreeAction(
          atLeast: Duration.zero,
          atMost: const Duration(milliseconds: 300),
          perStep: const Duration(milliseconds: 100),
        ),
      );
      expect(s.state.login.preloadSteps, [
        PreloadStep.tree,
        PreloadStep.sites,
      ]);
      expect(SelectSite(s.state).shownWorkspaces, [
        Workspace.explorer,
        Workspace.views,
        Workspace.history,
        Workspace.access,
      ]);
      await s.dispatchAndWait(ShowExplorerAction());
      for (var i = 0; i < 20; i++) {
        await s.dispatchAndWait(SelectNodeAction('$_root/downstream/mock/g$i'));
      }
      await s.dispatchAndWait(SampleTrafficAction());
      await s.dispatchAndWait(FollowFlowsAction(show: true));
      await s.dispatchAndWait(ShowLinksAction());
      await s.dispatchAndWait(ShowSitesAction());
      await s.dispatchAndWait(ShowSystemAction());
      await s.dispatchAndWait(ShowAssistantAction(shown: true));
      await s.dispatchAndWait(ShowAccessAction());
      await s.dispatchAndWait(ShowHistoryAction());
      await Future<void>.delayed(const Duration(milliseconds: 50));
      expect(_outside(api), isEmpty, reason: '${_outside(api)}');
    });
  }

  test('new rights from the me stream show at once, with a notice', () async {
    final (s, _) = await _logIn(_viewer());
    // the same document: nothing changes
    final before = s.state;
    await s.dispatchAndWait(ApplyIdentityAction(_viewer()));
    expect(identical(s.state.site, before.site), isTrue);
    // an operator now
    const write = SectionReach(any: Perm.write, all: Perm.write);
    const read = SectionReach(any: Perm.read, all: Perm.read);
    final op = _viewer().copyWith(
      roles: const ['operator'],
      max: Perm.write,
      reach: const SessionReach(
        sections: {
          SiteSection.downstream: write,
          SiteSection.dataflows: read,
          SiteSection.storage: write,
        },
      ),
    );
    await s.dispatchAndWait(ApplyIdentityAction(op));
    expect(s.state.site.role, 'operator');
    expect(
      SelectSite(s.state).shownWorkspaces,
      contains(Workspace.flows),
    );
    expect(
      s.state.problems.notices.map((n) => n.kind),
      contains(NoticeKind.rightsChanged),
    );
  });
}
