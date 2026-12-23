import 'package:async_redux/async_redux.dart';
import 'package:business/redux/app_state.dart';
import 'package:business/redux/assistant/actions/retrieve_agent_action.dart';
import 'package:business/redux/flow_editor/actions/load_flow_action.dart';
import 'package:business/redux/flow_editor/actions/propose_flow_action.dart';
import 'package:business/redux/flow_editor/actions/remove_blocks_action.dart';
import 'package:business/redux/links/actions/retrieve_links_action.dart';
import 'package:business/redux/login/actions/log_in_action.dart';
import 'package:business/redux/login/actions/set_gateway_action.dart';
import 'package:business/redux/login/actions/set_password_action.dart';
import 'package:business/redux/login/actions/set_user_action.dart';
import 'package:business/redux/tasks/actions/retrieve_task_record_action.dart';
import 'package:business/wyrm/flow_view/flow_view.dart' show newFlowId;
import 'package:business/wyrm/holds.dart';
import 'package:business/wyrm/mappers/agent_task_mapper.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:models/flow_proposal.dart';
import 'package:models/notice_kind.dart';
import 'package:wyrm_client/wyrm_client.dart';

import 'support/agent_records.dart';
import 'support/catalog_0229.dart';
import 'support/fake_wyrm.dart';

/// A flow the assistant proposes, opened in the flow editor as a draft
/// that is not deployed (ADR 0049, amendment 2026-12-23).
void main() {
  const agent = 'wy/central/downstream/agent';
  const flows = 'wy/central/dataflows';
  late FakeWyrmApi api;
  late Store<AppState> s;

  /// The flow [id] as the broker keeps it, in [version].
  void deployed(String id, int version) =>
      api.invokes['$flows/$id ▸ history'] = [
        Value.from([
          {
            'id': id,
            'version': version,
            'nodes': {
              'old': {'type': 'number', 'value': 1},
            },
            'edges': <Object?>[],
          },
        ]),
      ];

  setUp(() async {
    final login = FakeLogin();
    api = login.session.api;
    s = fakeStore(login: login);
    await s.dispatchAndWait(SetGatewayAction('http://g'));
    await s.dispatchAndWait(SetUserAction('admin'));
    await s.dispatchAndWait(SetPasswordAction('pw'));
    await s.dispatchAndWait(LogInAction());
    api
      ..children_['wy/central/sys/links'] = [Child('agent', NodeMeta())]
      ..metas['wy/central/sys/links/agent'] = NodeMeta(
        attr: {'driver': const VStr('agent')},
      )
      ..metas[agent] = NodeMeta()
      ..children_['$agent/tasks'] = [Child('t-1', NodeMeta())]
      ..invokes['$flows ▸ node_types'] = [Value.from(catalog0229())];
    await s.dispatchAndWait(RetrieveLinksAction());
    await s.dispatchAndWait(RetrieveAgentAction());
  });

  Future<FlowProposal> proposed(Map<String, Object?> record) async {
    api.docs['$agent/tasks/t-1 ~state'] = taskRecord(record);
    await s.dispatchAndWait(RetrieveTaskRecordAction('t-1'));
    return s.state.tasks.table['t-1']!.plan.first.flow!;
  }

  List<NoticeKind?> notices() => [
    for (final n in s.state.problems.notices) n.kind,
  ];

  test('a changed flow opens as a draft on the version it was written '
      'on, and nothing is deployed', () async {
    deployed('co2', 3);
    await proposed(deployRecord());
    s.dispatchSync(ProposeFlowAction('t-1', 1));
    await s.dispatchAndWait(LoadFlowAction('co2', route: 'co2'));

    final e = s.state.flowEditor;
    expect((e.flowId, e.version, e.dirty), ('co2', 3, true));
    expect(e.draft!.blocks.keys, unorderedEquals(['all', 'damper']));
    // what is deployed is there to compare with
    expect(e.deployed!.blocks.keys, ['old']);
    expect(api.calls.where((c) => c.action == 'deploy'), isEmpty);
  });

  test('a new flow opens as a new draft under its name', () async {
    await proposed(deployRecord(base: null));
    s.dispatchSync(ProposeFlowAction('t-1', 1));
    await s.dispatchAndWait(
      LoadFlowAction(newFlowId, isNew: true, route: newFlowId),
    );

    final e = s.state.flowEditor;
    expect((e.flowId, e.version, e.dirty), ('co2', 0, true));
    expect(e.draft!.blocks, hasLength(2));

    // the next new flow is empty
    await s.dispatchAndWait(
      LoadFlowAction(newFlowId, isNew: true, route: newFlowId),
    );
    expect(s.state.flowEditor.draft!.blocks, isEmpty);
  });

  test(
    'opened again, the draft keeps the changes made in the editor',
    () async {
      deployed('co2', 3);
      await proposed(deployRecord());
      s.dispatchSync(ProposeFlowAction('t-1', 1));
      await s.dispatchAndWait(LoadFlowAction('co2', route: 'co2'));
      s
        ..dispatchSync(RemoveBlocksAction({'damper'}))
        ..dispatchSync(ProposeFlowAction('t-1', 1));
      await s.dispatchAndWait(LoadFlowAction('co2', route: 'co2'));

      expect(s.state.flowEditor.draft!.blocks.keys, ['all']);
    },
  );

  test('a proposal on a version that is no longer deployed is dropped, '
      'and a notice says so', () async {
    deployed('co2', 4);
    await proposed(deployRecord());
    s.dispatchSync(ProposeFlowAction('t-1', 1));
    await s.dispatchAndWait(LoadFlowAction('co2', route: 'co2'));

    final e = s.state.flowEditor;
    expect((e.version, e.dirty), (4, false));
    expect(e.draft!.blocks.keys, ['old']);
    expect(notices(), contains(NoticeKind.proposalOutdated));
  });

  test('changes of another flow nobody deployed are not lost', () async {
    deployed('tank', 1);
    await s.dispatchAndWait(LoadFlowAction('tank', route: 'tank'));
    s.dispatchSync(RemoveBlocksAction({'old'}));
    final flow = await proposed(deployRecord());

    expect(
      _Read(s.state).openFlowHold(flow),
      isA<HoldFlowUnsaved>().having((h) => h.flow, 'flow', 'tank'),
    );
    s.dispatchSync(ProposeFlowAction('t-1', 1));
    expect(s.state.flowEditor.flowId, 'tank');
  });

  test('a definition Studio cannot draw stays on the card', () async {
    final flow = await proposed(deployRecord(reads: false));
    expect(flow.draft, isNull);
    expect(_Read(s.state).openFlowHold(flow), isA<HoldFlowUnreadable>());
    s.dispatchSync(ProposeFlowAction('t-1', 1));
    expect(s.state.flowEditor.draft, isNull);
  });

  test('a saved plan deploys the same definition', () {
    final record = deployRecord();
    final t = taskOf(taskRecord(record));
    final [step] = planFile(t)['steps']! as List<Object?>;
    final def = ((record['plan']! as List).single as Map)['def'];
    expect(step, {
      'invoke': flows,
      'action': 'deploy',
      'args': {'def': def},
    });
  });
}

final class _Read with Selectors, NothingInFlight {
  _Read(this.state);

  @override
  final AppState state;
}
