import 'package:async_redux/async_redux.dart';
import 'package:business/redux/app_state.dart';
import 'package:business/redux/changes/actions/apply_changes_action.dart';
import 'package:business/redux/links/actions/get_link_log_action.dart';
import 'package:business/redux/links/actions/remove_link_action.dart';
import 'package:business/redux/links/actions/retrieve_links_action.dart';
import 'package:business/redux/links/actions/start_link_action.dart';
import 'package:business/redux/links/actions/update_link_params_action.dart';
import 'package:business/redux/login/actions/log_in_action.dart';
import 'package:business/redux/login/actions/set_gateway_action.dart';
import 'package:business/redux/login/actions/set_password_action.dart';
import 'package:business/redux/login/actions/set_user_action.dart';
import 'package:business/redux/quarantine/actions/approve_quarantine_action.dart';
import 'package:business/redux/quarantine/actions/retrieve_quarantine_action.dart';
import 'package:business/redux/quarantine/actions/set_admission_options_action.dart';
import 'package:business/wyrm/failures.dart';
import 'package:business/wyrm/link_directions.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:models/apply_refusal.dart';
import 'package:models/catalog_row.dart';
import 'package:models/change_side.dart';
import 'package:models/error_call.dart';
import 'package:models/error_hint.dart';
import 'package:models/link_direction.dart';
import 'package:models/link_group.dart';
import 'package:models/link_info.dart';
import 'package:models/link_mode.dart';
import 'package:models/output_row.dart';
import 'package:models/quarantine_entry.dart';
import 'package:models/quarantine_kind.dart';
import 'package:wyrm_client/wyrm_client.dart';

import 'support/fake_wyrm.dart';

void main() {
  late FakeLogin login;
  late FakeWyrmApi api;
  late Store<AppState> s;

  setUp(() async {
    login = FakeLogin();
    api = login.session.api;
    s = fakeStore(login: login);
    await s.dispatchAndWait(SetGatewayAction('http://g'));
    await s.dispatchAndWait(SetUserAction('admin'));
    await s.dispatchAndWait(SetPasswordAction('pw'));
    await s.dispatchAndWait(LogInAction());
  });

  test('RetrieveLinksAction reads each link by its meta', () async {
    api.children_['wy/central/sys/links'] = [Child('modbus', NodeMeta())];
    api.metas['wy/central/sys/links/modbus'] = NodeMeta(
      attr: {'driver': const VStr('modbus'), 'mode': const VStr('process')},
    );

    await s.dispatchAndWait(RetrieveLinksAction());

    final l = s.state.links.table['modbus']!;
    expect(l.driver, 'modbus');
    expect(l.mode, LinkMode.process);
    expect(s.state.links.view, ['modbus']);
  });

  test(
    'RetrieveLinksAction places each link by what the broker says '
    '(ADR 0056): its output row first, else its catalog row, else in',
    () async {
      api.children_['wy/central/sys/links'] = [
        for (final id in ['plc', 'pg', 'files', 'sched', 'zip', 'gone'])
          Child(id, NodeMeta()),
      ];
      for (final (id, driver) in [
        ('plc', 'modbus'),
        ('pg', 'pkg:postgres'),
        ('files', 's3'),
        ('sched', 'agent'),
        ('zip', 'pkg:acme'),
        ('gone', 'pkg:old-sync'),
      ]) {
        api.metas['wy/central/sys/links/$id'] = NodeMeta(
          attr: {'driver': VStr(driver)},
        );
      }
      api.metas['wy/central/sys/links'] = NodeMeta(
        attr: {
          'catalog': Value.from([
            {'id': 'driver:modbus', 'direction': 'in'},
            {'id': 'package:postgres', 'direction': 'out'},
            {'id': 'driver:s3', 'direction': 'both'},
            {'id': 'driver:agent', 'direction': 'site'},
          ]),
        },
      );
      // a package that left the index is still placed by its output row
      api.metas['wy/central/sys/upstream'] = NodeMeta(
        attr: {
          'outputs': Value.from([
            {'link': 'pg', 'driver': 'pkg:postgres', 'direction': 'out'},
            {'link': 'files', 'driver': 's3', 'direction': 'both'},
            {'link': 'gone', 'driver': 'pkg:old-sync', 'direction': 'out'},
            {'link': 'uplink', 'builtin': true, 'direction': 'out'},
          ]),
        },
      );

      await s.dispatchAndWait(RetrieveLinksAction());

      expect(s.state.links.directions.unlock, {
        'plc': LinkDirection.inward,
        'pg': LinkDirection.out,
        'files': LinkDirection.both,
        'sched': LinkDirection.site,
        'gone': LinkDirection.out,
      });
      final sel = _Sel(s.state);
      expect(
        sel.directionOfLink(s.state.links.table['zip']!),
        LinkDirection.inward,
      );
      expect(
        [
          for (final g in sel.localLinkGroups)
            '${g.group.name}: ${[for (final l in g.links) l.id].join(' ')}',
        ],
        [
          'devices: plc files zip',
          'outputs: pg files gone',
          'siteServices: sched',
        ],
      );
    },
  );

  test('linkDirectionsOf: the output row wins over the catalog row, the '
      'catalog row over the default in', () {
    const links = [
      LinkInfo(id: 'a', driver: 's3'),
      LinkInfo(id: 'b', driver: 's3'),
      LinkInfo(id: 'c', driver: 'modbus'),
    ];
    final d = linkDirectionsOf(
      links,
      catalog: const {
        'driver:s3': CatalogRow(
          id: 'driver:s3',
          direction: LinkDirection.inward,
        ),
      },
      outputs: const [OutputRow(link: 'a', direction: LinkDirection.both)],
    );
    // a: its output row (both) over its catalog row (in); b: its catalog
    // row; c: neither, so it is left out and reads as in
    expect(d.unlock, {'a': LinkDirection.both, 'b': LinkDirection.inward});
    expect(linkGroupsOf(links, d.unlock).map((g) => g.group), [
      LinkGroup.devices,
      LinkGroup.outputs,
    ]);
  });

  test(
    'a broker before ADR 0056 places no link: every one brings data in',
    () async {
      api.children_['wy/central/sys/links'] = [Child('pg', NodeMeta())];
      api.metas['wy/central/sys/links/pg'] = NodeMeta(
        attr: {'driver': const VStr('pkg:postgres')},
      );

      await s.dispatchAndWait(RetrieveLinksAction());

      expect(s.state.links.directions, isEmpty);
      expect(
        [for (final g in _Sel(s.state).localLinkGroups) g.group],
        [LinkGroup.devices],
      );
    },
  );

  test('Start runs the action on sys/links/<id>', () async {
    api.invokes['wy/central/sys/links/modbus ▸ start'] = [];

    final status = await s.dispatchAndWait(StartLinkAction('modbus'));

    expect(status.isCompletedOk, isTrue);
    expect(
      api.calls.last.toString(),
      contains('wy/central/sys/links/modbus ▸ start'),
    );
  });

  test('a refusal is a user error with the broker message', () async {
    api.errors['wy/central/sys/links/modbus ▸ remove'] = WyrmException.of(
      Status.permissionDenied,
      'needs config',
    );

    final status = await s.dispatchAndWait(RemoveLinkAction('modbus'));

    expect(status.originalError, isA<UserException>());
    expect(
      (status.originalError! as UserException).reason,
      contains('needs config'),
    );
  });

  test('get_log rows become lines', () async {
    api.invokes['wy/central/sys/links/modbus ▸ get_log'] = [
      Value.from([
        {'time': 't1', 'level': 'warn', 'message': 'cannot connect'},
        {'time': 't2', 'level': 'info', 'message': 'up'},
      ]),
    ];

    await s.dispatchAndWait(GetLinkLogAction('modbus'));

    expect(s.state.links.log, ['t1  WARN  cannot connect', 't2  INFO  up']);
  });

  test('Edit params stages an update, Apply runs it', () async {
    await s.dispatchAndWait(
      UpdateLinkParamsAction('modbus', '{"connections": {}}', rev: 1),
    );
    expect(s.state.changes.view, hasLength(1));
    final c = s.state.changes.table.values.single;
    expect(
      (c.action, c.level, c.from),
      ('update', Perm.config, const ChangeSide.rev(1)),
    );

    api.invokes['wy/central/sys/links/modbus ▸ update'] = [const VInt(2)];
    await s.dispatchAndWait(ApplyChangesAction());

    expect(s.state.changes.view, isEmpty);
    final update = api.calls.lastWhere((c) => c.op == 'invoke');
    expect(update.args?['params'], isA<VMap>());
  });

  test('Apply stops at the first refusal and keeps the rest', () async {
    await s.dispatchAndWait(SetAdmissionOptionsAction(holdUnknown: true));
    await s.dispatchAndWait(SetAdmissionOptionsAction(allowAll: true));
    api.errors['wy/central/sys/enable_quarantine'] = WyrmException.of(
      Status.permissionDenied,
      'no',
    );

    await s.dispatchAndWait(ApplyChangesAction());

    expect(s.state.changes.view, hasLength(2), reason: 'nothing after it ran');
    expect(
      s.state.changes.message,
      isA<ApplyRefusalRefused>()
          .having(
            (r) => r.refusal.status.known,
            'status',
            Status.permissionDenied,
          )
          .having((r) => r.refusal.message, 'message', contains('no'))
          .having((r) => r.refusal.key, 'key', isNotNull),
    );
    expect(api.calls.where((c) => c.op == 'set'), hasLength(1));
  });

  test(
    'quarantine entries come with their approve form; approve sends it',
    () async {
      api.children_['wy/central/sys/quarantine'] = [
        Child('plc-gw-7', NodeMeta()),
      ];
      api.metas['wy/central/sys/quarantine/plc-gw-7'] = NodeMeta(
        display: 'plc-gw-7',
        attr: {'kind': const VStr('link')},
        actions: {
          'approve': ActionMeta()
            ..params['name'] = ParamMeta(ty: TypeCode.string)
            ..params['group'] = ParamMeta(enumValues: ['engineer', 'operator']),
        },
      );
      await s.dispatchAndWait(RetrieveQuarantineAction());
      expect(s.state.quarantine.forms['plc-gw-7']!.map((p) => p.name), [
        'name',
        'group',
      ]);

      api.invokes['wy/central/sys/quarantine/plc-gw-7 ▸ approve'] = [];
      await s.dispatchAndWait(
        ApproveQuarantineAction('plc-gw-7', {'name': '', 'group': 'engineer'}),
      );

      expect(api.calls.last.args?['group'], const VStr('engineer'));
      expect(api.calls.last.args?['name'], isNull, reason: 'empty is left out');
      expect(s.state.quarantine.view, isEmpty);
    },
  );

  test('a quarantine entry of a kind Studio does not know is not shown as a '
      'link', () async {
    api.children_['wy/central/sys/quarantine'] = [
      Child('plc-gw-7', NodeMeta()),
      Child('gw-9', NodeMeta()),
      Child('old', NodeMeta()),
    ];
    api.metas['wy/central/sys/quarantine/plc-gw-7'] = NodeMeta(
      attr: {'kind': const VStr('link')},
    );
    api.metas['wy/central/sys/quarantine/gw-9'] = NodeMeta(
      attr: {'kind': const VStr('gateway')},
      actions: {'approve': ActionMeta()},
    );
    // no `kind` at all: not a link by default
    api.metas['wy/central/sys/quarantine/old'] = NodeMeta();

    await s.dispatchAndWait(RetrieveQuarantineAction());

    // it does not vanish: it waits in the table as one that was not read
    expect(s.state.quarantine.view, ['plc-gw-7', 'gw-9', 'old']);
    final table = s.state.quarantine.table;
    expect(table['plc-gw-7'], isA<QuarantineLink>());
    expect(table['gw-9'], isA<QuarantineNotRead>());
    expect(table['old'], isA<QuarantineNotRead>());
    // and no Authorize form is offered for what was not read
    expect(s.state.quarantine.forms.keys, isEmpty);
    // it is neither a link that waits nor a broker that asks to join
    expect(_Sel(s.state).oldestWaitingLink?.node, 'plc-gw-7');
    // the wire never names this kind
    expect(QuarantineKind.fromWire(''), isNull);

    // Approve of an entry that was not read, or that is not in the table,
    // is refused by the action itself: nothing is sent (#140)
    for (final node in ['gw-9', 'nobody']) {
      final status = await s.dispatchAndWait(
        ApproveQuarantineAction(node, {'name': 'x'}),
      );
      expect(status.isCompletedFailed, isTrue, reason: node);
      final e = (status.originalError! as StudioException).error;
      expect(
        (e.hint, e.call),
        (const ErrorHint.stepBlocked(), const ErrorCall.named('approve')),
        reason: node,
      );
    }
    expect(api.calls.where((c) => c.op == 'invoke'), isEmpty);
    expect(s.state.quarantine.view, ['plc-gw-7', 'gw-9', 'old']);
  });

  test('the held flag and the first time of a quarantine entry are read; no '
      'source address (#165)', () async {
    api.children_['wy/central/sys/quarantine'] = [Child('dev-7', NodeMeta())];
    api.metas['wy/central/sys/quarantine/dev-7'] = NodeMeta(
      attr: {
        'kind': const VStr('link'),
        'first_seen': const VInt(1764547200),
        'last_seen': const VInt(1764547200),
        'attempts': const VInt(0),
        'held': const VBool(true),
      },
    );
    await s.dispatchAndWait(RetrieveQuarantineAction());
    final e = s.state.quarantine.table['dev-7']!;
    expect(e, isA<QuarantineLink>());
    expect(e.held, isTrue);
  });
}

/// The selectors over a state.
class _Sel with Selectors, NothingInFlight {
  _Sel(this.state);

  @override
  final AppState state;
}
