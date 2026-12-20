import 'dart:convert';
import 'dart:io';
import 'dart:typed_data';

import 'package:archive/archive.dart';
import 'package:async_redux/async_redux.dart';
import 'package:business/redux/app_state.dart';
import 'package:business/redux/backups/actions/apply_restore_action.dart';
import 'package:business/redux/backups/actions/back_up_action.dart';
import 'package:business/redux/backups/actions/cancel_download_action.dart';
import 'package:business/redux/backups/actions/change_backup_form_action.dart';
import 'package:business/redux/backups/actions/check_restore_action.dart';
import 'package:business/redux/backups/actions/close_backup_action.dart';
import 'package:business/redux/backups/actions/create_backup_action.dart';
import 'package:business/redux/backups/actions/download_backup_action.dart';
import 'package:business/redux/backups/actions/estimate_backup_action.dart';
import 'package:business/redux/backups/actions/follow_restore_action.dart';
import 'package:business/redux/backups/actions/open_backup_action.dart';
import 'package:business/redux/backups/actions/remove_backup_action.dart';
import 'package:business/redux/backups/actions/restore_action.dart';
import 'package:business/redux/backups/actions/retrieve_backups_action.dart';
import 'package:business/redux/backups/actions/retrieve_send_connections_action.dart';
import 'package:business/redux/backups/actions/send_backup_action.dart';
import 'package:business/redux/backups/actions/set_backup_form_action.dart';
import 'package:business/redux/backups/actions/upload_restore_action.dart';
import 'package:business/redux/broker_update/actions/open_broker_update_action.dart';
import 'package:business/redux/common/action.dart';
import 'package:business/redux/link_install/actions/check_package_action.dart';
import 'package:business/redux/link_install/actions/choose_install_source_action.dart';
import 'package:business/redux/link_install/actions/continue_install_action.dart';
import 'package:business/redux/link_install/actions/install_backup_action.dart';
import 'package:business/redux/link_install/actions/set_accept_rights_action.dart';
import 'package:business/redux/link_install/actions/set_method_action.dart';
import 'package:business/redux/link_install/actions/set_name_action.dart';
import 'package:business/redux/link_install/actions/set_source_action.dart';
import 'package:business/redux/links/actions/hide_links_action.dart';
import 'package:business/redux/links/actions/retrieve_links_action.dart';
import 'package:business/redux/links/actions/show_links_action.dart';
import 'package:business/redux/live/actions/set_live_values_action.dart';
import 'package:business/redux/live/actions/unwatch_keys_action.dart';
import 'package:business/redux/live/actions/watch_keys_action.dart';
import 'package:business/redux/login/actions/log_in_action.dart';
import 'package:business/redux/login/actions/set_gateway_action.dart';
import 'package:business/redux/login/actions/set_password_action.dart';
import 'package:business/redux/login/actions/set_user_action.dart';
import 'package:business/redux/session/actions/log_out_action.dart';
import 'package:business/redux/site/actions/reload_shown_action.dart';
import 'package:business/redux/site/actions/set_connected_action.dart';
import 'package:business/redux/site/actions/view_site_action.dart';
import 'package:business/redux/system/actions/set_shown_action.dart';
import 'package:business/redux/updates/actions/open_update_action.dart';
import 'package:business/wyrm/backup_plan.dart';
import 'package:business/wyrm/decode/backup_job.dart';
import 'package:business/wyrm/decode/plain_value.dart';
import 'package:business/wyrm/failures.dart';
import 'package:business/wyrm/package_check.dart';
import 'package:business/wyrm/transfer.dart';
import 'package:crypto/crypto.dart';
import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:models/backup_job.dart';
import 'package:models/backup_link_facts.dart';
import 'package:models/backup_place.dart';
import 'package:models/backup_sealed.dart';
import 'package:models/backup_section.dart';
import 'package:models/backup_stage.dart';
import 'package:models/backup_status.dart';
import 'package:models/backups_read.dart';
import 'package:models/error_call.dart';
import 'package:models/error_hint.dart';
import 'package:models/install_path.dart';
import 'package:models/install_phase.dart';
import 'package:models/install_source.dart';
import 'package:models/install_step.dart';
import 'package:models/link_mode.dart';
import 'package:models/live_value.dart';
import 'package:models/manifest_fault.dart';
import 'package:models/manifest_problem.dart';
import 'package:models/package_check.dart';
import 'package:models/package_check_result.dart';
import 'package:models/package_finding.dart';
import 'package:models/package_method.dart';
import 'package:models/restore_keys.dart';
import 'package:models/restore_link_state.dart';
import 'package:models/restore_mode.dart';
import 'package:models/schema_pair.dart';
import 'package:models/unreadable_part.dart';
import 'package:wyrm_client/wyrm_client.dart';

import 'support/fake_wyrm.dart';

const _b = 'wy/central/sys/backups';
const _secret = 'correct-horse-battery';

Uint8List _bytes(int n) =>
    Uint8List.fromList([for (var i = 0; i < n; i++) i % 251]);

/// Answers `download_part` of [data] from the offset and length asked for.
List<Value> Function(Value?) _serve(Uint8List data) => (args) {
  final offset = (args!['offset']! as VInt).v;
  final len = (args['length']! as VInt).v;
  final end = (offset + len).clamp(0, data.length);
  return [
    VMap({
      'data': VBytes(data.sublist(offset, end)),
      'offset': VInt(offset),
      'size': VInt(data.length),
      'eof': VBool(end == data.length),
    }),
  ];
};

Uint8List _linkBackup({String how = 'broker', String kind = 'link'}) {
  final a = Archive()
    ..addFile(
      ArchiveFile.string(
        'manifest.json',
        jsonEncode({
          'wyrm_backup': 1,
          'kind': kind,
          'site': 'plant',
          'broker': '0.1.0',
          'created': '2026-11-13T15:40:00Z',
          'sealed': {'how': how},
          'link': {
            'id': 'modbus',
            'driver': 'pkg:modbus',
            'mode': 'process',
            'package': 'modbus',
            'version': '0.5.0',
          },
          'sections': [
            {'name': 'settings', 'files': <Object>[]},
            {'name': 'data', 'files': <Object>[]},
            {'name': 'package', 'files': <Object>[]},
          ],
        }),
      ),
    );
  return Uint8List.fromList(ZipEncoder().encode(a));
}

/// The selectors over a state.
class _Sel with Selectors, NothingInFlight {
  _Sel(this.state);

  @override
  final AppState state;
}

/// ADR 0048 §3: backups, the transfer in parts, restore, and Add a link ▸
/// From backup, against a fake session.
void main() {
  late FakeWyrmApi api;
  late Store<AppState> s;

  /// Live values of the kept backup [id], as the live service hands them.
  void live(String id, Map<String, Object?> values) => s.dispatchSync(
    SetLiveValuesAction({
      for (final e in values.entries)
        '$_b/$id/${e.key}': LiveValue(
          time: DateTime.utc(2026, 11, 13, 16),
          value: plainValueOf(e.value),
        ),
    }),
  );

  setUp(() async {
    final login = FakeLogin();
    api = login.session.api;
    s = fakeStore(login: login);
    await s.dispatchAndWait(SetGatewayAction('http://g'));
    await s.dispatchAndWait(SetUserAction('admin'));
    await s.dispatchAndWait(SetPasswordAction('pw'));
    await s.dispatchAndWait(LogInAction());
    api
      ..metas[_b] = NodeMeta(
        attr: {
          'export_secrets': const VBool(true),
          'keep_days': const VInt(7),
          'sections': const VArray([
            VStr('control'),
            VStr('keys'),
            VStr('dataflows'),
            VStr('storage'),
            VStr('history'),
            VStr('links'),
            VStr('packages'),
            VStr('config'),
          ]),
          'send_links': const VArray([
            VMap({'link': VStr('files'), 'folder': VStr('site/backups')}),
          ]),
        },
      )
      ..children_[_b] = [Child('b1', NodeMeta())]
      ..metas['$_b/b1'] = NodeMeta(
        attr: {
          'kind': const VStr('full'),
          'name': const VStr('central-2026-11-13-1540.wyrm-backup'),
          'sections': const VArray([VStr('control'), VStr('storage')]),
          'sealed': const VStr('none'),
          'by': const VStr('user:admin'),
        },
      );
    await s.dispatchAndWait(RetrieveBackupsAction());
  });

  Iterable<Call> invokes(String action) =>
      api.calls.where((c) => c.op == 'invoke' && c.action == action);

  group('transfer in parts', () {
    test('an upload sends parts of the broker size, in order', () async {
      final data = _bytes(250);
      final sent = <int>[];
      api
        ..invokes['$_b ▸ restore_begin'] = [
          const VMap({
            'upload': VStr('u1'),
            'part_size': VInt(100),
            'max_part': VInt(160),
          }),
        ]
        ..invokes['$_b ▸ restore_part'] = [
          const VMap({'received': VInt(0)}),
        ];

      final id = await uploadParts(
        api,
        _b,
        size: data.length,
        read: (o, n) async => data.sublist(o, o + n),
        onProgress: sent.add,
      );

      expect(id, 'u1');
      expect(invokes('restore_begin').single.args!['size'], const VInt(250));
      final parts = invokes('restore_part').toList();
      expect(parts.map((c) => c.args!['offset']), const [
        VInt(0),
        VInt(100),
        VInt(200),
      ]);
      expect((parts.last.args!['data']! as VBytes).v.length, 50);
      expect(parts.every((c) => c.args!['upload'] == const VStr('u1')), isTrue);
      expect(sent, [100, 200, 250]);
    });

    test('a part is never above max_part', () async {
      api
        ..invokes['$_b ▸ restore_begin'] = [
          const VMap({
            'upload': VStr('u1'),
            'part_size': VInt(4096),
            'max_part': VInt(64),
          }),
        ]
        ..invokes['$_b ▸ restore_part'] = [const VMap({})];
      final data = _bytes(100);

      await uploadParts(
        api,
        _b,
        size: 100,
        read: (o, n) async => data.sublist(o, o + n),
      );

      expect(
        invokes('restore_part')
            .map((c) => (c.args!['data']! as VBytes).v.length),
        [64, 36],
      );
    });

    test('a cancelled or failed upload is dropped on the broker', () async {
      api
        ..invokes['$_b ▸ restore_begin'] = [
          const VMap({
            'upload': VStr('u1'),
            'part_size': VInt(10),
            'max_part': VInt(16 << 20),
          }),
        ]
        ..invokes['$_b ▸ restore_part'] = [const VMap({})]
        ..invokes['$_b ▸ restore_abort'] = [];
      final data = _bytes(40);
      var parts = 0;

      await expectLater(
        uploadParts(
          api,
          _b,
          size: 40,
          read: (o, n) async => data.sublist(o, o + n),
          cancelled: () => parts++ == 2,
        ),
        throwsA(isA<TransferCancelled>()),
      );

      expect(invokes('restore_part'), hasLength(2));
      expect(invokes('restore_abort').single.args!['upload'], const VStr('u1'));

      api.calls.clear();
      api.errors['$_b ▸ restore_part'] = WyrmException.of(
        Status.resourceExhausted,
        'no room',
      );
      await expectLater(
        uploadParts(
          api,
          _b,
          size: 40,
          read: (o, n) async => data.sublist(o, o + n),
        ),
        throwsA(anything),
      );
      expect(invokes('restore_abort'), hasLength(1));
    });

    test(
      'a download reads from 0 until eof, each part written in order',
      () async {
        final data = _bytes(250);
        api.answers['$_b/b1 ▸ download_part'] = _serve(data);
        final got = BytesBuilder();
        final progress = <(int, int)>[];

        final n = await downloadParts(
          api,
          '$_b/b1',
          part: 100,
          write: (p) async => got.add(p),
          onProgress: (done, size) => progress.add((done, size)),
        );

        expect(n, 250);
        expect(got.toBytes(), data);
        expect(progress, [(100, 250), (200, 250), (250, 250)]);
        expect(invokes('download_part').map((c) => c.args!['offset']), const [
          VInt(0),
          VInt(100),
          VInt(200),
        ]);
      },
    );

    test('by default a download asks for the 4 MiB the broker gives', () async {
      api.answers['$_b/b1 ▸ download_part'] = _serve(_bytes(10));
      await downloadParts(api, '$_b/b1', write: (_) async {});
      expect(
        invokes('download_part').single.args!['length'],
        const VInt(4 << 20),
      );
    });
  });

  group('sys/backups', () {
    test('its attributes and the kept backups are read', () {
      final b = s.state.backups;
      expect(b.exportSecrets, isTrue);
      expect(b.keepDays, 7);
      expect(b.sections, hasLength(8));
      expect(b.sendLinks.single.link, 'files');
      expect(b.sendLinks.single.folder, 'site/backups');
      expect(b.view, ['b1']);
      expect(b.table['b1']!.name, endsWith('.wyrm-backup'));
      expect(b.table['b1']!.by, 'user:admin');
    });

    test(
      'a broker without sys/backups offers none and fails nothing',
      () async {
        api.metas.remove(_b);

        final status = await s.dispatchAndWait(RetrieveBackupsAction());

        expect(status.isCompletedOk, isTrue);
        expect(s.state.backups.sections, isEmpty);
        expect(s.state.backups.view, isEmpty);
      },
    );

    test('a read that fails is not "no sys/backups", and is read again '
        '(audit 3 of #135, 8)', () async {
      // before any read nothing is known of the broker
      final fresh = fakeStore(login: FakeLogin());
      expect(fresh.state.backups.availability, BackupsRead.unknown);

      // a site whose first read fails, while no screen shows backups
      const plant = 'wy/plant/sys/backups';
      api.errors[plant] = WyrmException.of(Status.timeout, 'no answer');
      await s.dispatchAndWait(ViewSiteAction('plant'));
      expect(s.state.backups.availability, BackupsRead.unknown);
      final failed = await s.dispatchAndWait(RetrieveBackupsAction());
      expect(failed.isCompletedFailed, isTrue);
      expect(s.state.backups.availability, BackupsRead.failed);
      expect(_Sel(s.state).backupsOffered, isFalse);

      // the next read of what is shown asks again, and may be answered
      api
        ..errors.remove(plant)
        ..metas[plant] = api.metas[_b]!
        ..children_[plant] = [];
      s.dispatchSync(SetShownAction(true));
      await s.dispatchAndWait(ReloadShownAction());
      expect(s.state.backups.availability, BackupsRead.read);
      expect(_Sel(s.state).backupsOffered, isTrue);

      // a later read that fails keeps what was read
      api.errors[plant] = WyrmException.of(Status.timeout, 'no answer');
      await s.dispatchAndWait(RetrieveBackupsAction(quiet: true));
      expect(s.state.backups.availability, BackupsRead.read);
      expect(s.state.backups.sections, hasLength(8));

      // and the broker that says it has none is the only "absent"
      api.errors[plant] = WyrmException.of(Status.notFound, 'no such node');
      await s.dispatchAndWait(RetrieveBackupsAction());
      expect(s.state.backups.availability, BackupsRead.absent);
    });

    test('a site change while a screen shows backups reads the new '
        "site's (audit 4 of #135, 2)", () async {
      const edge = 'wy/edge/sys/backups';
      api
        ..metas[edge] = api.metas[_b]!
        ..children_[edge] = [];
      for (final (screen, show, hide) in <(String, Action, Action)>[
        ('System', SetShownAction(true), SetShownAction(false)),
        ('Links', ShowLinksAction(), HideLinksAction()),
      ]) {
        await s.dispatchAndWait(ViewSiteAction('central'));
        await s.dispatchAndWait(show);
        await s.dispatchAndWait(RetrieveBackupsAction());
        expect(s.state.backups.availability, BackupsRead.read, reason: screen);
        api.calls.clear();

        // the switch empties what was the old site's, and the shown screen
        // reads the new site's at once (`deps.reloads`)
        await s.dispatchAndWait(ViewSiteAction('edge'));
        await s.dispatchAndWait(ReloadShownAction());
        expect(
          api.calls.where((c) => c.op == 'meta' && c.key == edge),
          isNotEmpty,
          reason: screen,
        );
        expect(s.state.backups.availability, BackupsRead.read, reason: screen);
        expect(_Sel(s.state).backupsOffered, isTrue, reason: screen);

        // hidden, a switch reads nothing of backups
        await s.dispatchAndWait(hide);
        await s.dispatchAndWait(ViewSiteAction('central'));
        api.calls.clear();
        await s.dispatchAndWait(ReloadShownAction());
        expect(
          api.calls.where((c) => c.key.endsWith('sys/backups')),
          isEmpty,
          reason: screen,
        );
        expect(s.state.backups.availability, BackupsRead.unknown);
      }
    });

    test('the dialogs open only for backups that were read and list a '
        'section (audit 3 of #135, 7)', () async {
      expect(_Sel(s.state).backupsOffered, isTrue);
      api.metas[_b] = NodeMeta(
        attr: {'keep_days': const VInt(7), 'sections': const VArray([])},
      );
      await s.dispatchAndWait(RetrieveBackupsAction());
      expect(s.state.backups.availability, BackupsRead.read);
      expect(s.state.backups.sections, isEmpty);
      expect(_Sel(s.state).backupsOffered, isFalse);
    });

    test('the values of a backup overlay its meta; times are ISO texts', () {
      final j = backupLiveOf(
        const BackupJob(id: 'b1'),
        (leaf) => plainValueOf(switch (leaf) {
          'status' => 'done',
          'progress' => 100,
          'size' => 4096,
          'created' => '2026-11-13T15:40:12Z',
          'expires' => '2026-11-20T15:40:12Z',
          'send_status' => 'sending',
          'send_progress' => 40,
          _ => null,
        }),
        'b1',
      );
      expect(j.status, BackupStatus.done);
      expect(j.size, 4096);
      expect(j.created, DateTime.utc(2026, 11, 13, 15, 40, 12));
      expect(j.expires, DateTime.utc(2026, 11, 20, 15, 40, 12));
      expect(j.sendStatus, BackupSendStatus.sending);
      expect(j.sendProgress, 40);
    });

    test('a broker backup starts with every section but keys', () {
      s.dispatchSync(OpenBackupAction());
      expect(s.state.backups.stage, BackupStage.choose);
      expect(s.state.backups.chosen.contains(BackupSection.keys), isFalse);
      expect(s.state.backups.chosen.contains(BackupSection.history), isTrue);
      expect(s.state.backups.historyDays, 30);
    });

    test(
      'estimate asks for every section with the range and the links',
      () async {
        api.invokes['$_b ▸ estimate'] = [
          const VMap({
            'sections': VMap({'control': VInt(1200), 'history': VInt(5000)}),
            'total': VInt(6200),
          }),
        ];
        s
          ..dispatchSync(OpenBackupAction())
          ..dispatchSync(SetBackupFormAction(historyDays: 7));

        await s.dispatchAndWait(EstimateBackupAction());

        final args = invokes('estimate').single.args!;
        expect((args['sections']! as VArray).v, hasLength(8));
        expect(args['history_days'], const VInt(7));
        expect(args['passphrase'], isNull);
        expect(s.state.backups.estimate[BackupSection.history], 5000);
      },
    );

    test(
      'create sends what is ticked; the passphrase is in no state',
      () async {
        api.invokes['$_b ▸ create'] = [
          const VMap({'id': VStr('b2')}),
        ];
        s
          ..dispatchSync(OpenBackupAction())
          ..dispatchSync(SetBackupFormAction(toggle: BackupSection.keys))
          ..dispatchSync(SetBackupFormAction(toggle: BackupSection.history))
          ..dispatchSync(SetBackupFormAction(toggle: BackupSection.packages))
          // `control` cannot be unticked.
          ..dispatchSync(SetBackupFormAction(toggle: BackupSection.control));

        await s.dispatchAndWait(CreateBackupAction(passphrase: _secret));

        final args = invokes('create').single.args!;
        expect(
          [for (final v in (args['sections']! as VArray).v) (v as VStr).v],
          ['control', 'keys', 'dataflows', 'storage', 'links', 'config'],
        );
        expect(args['passphrase'], const VStr(_secret));
        expect(args['history_days'], isNull);
        expect(args['links'], isNull);
        expect(s.state.backups.stage, BackupStage.job);
        expect(s.state.backups.job, 'b2');
        expect('${s.state}', isNot(contains(_secret)));
      },
    );

    test('unticked links are named by the ones that stay', () async {
      api
        ..children_['wy/central/sys/links'] = [
          Child('modbus', NodeMeta()),
          Child('s7', NodeMeta()),
        ]
        ..metas['wy/central/sys/links/modbus'] = NodeMeta()
        ..metas['wy/central/sys/links/s7'] = NodeMeta()
        ..invokes['$_b ▸ create'] = [
          const VMap({'id': VStr('b2')}),
        ];
      await s.dispatchAndWait(RetrieveLinksAction());
      s
        ..dispatchSync(OpenBackupAction())
        ..dispatchSync(SetBackupFormAction(toggleLink: 's7'));

      await s.dispatchAndWait(CreateBackupAction());

      final args = invokes('create').single.args!;
      expect(args['links'], const VArray([VStr('modbus')]));
      expect(args['passphrase'], isNull);
    });

    test('a link backup calls the link with its sections', () async {
      const key = 'wy/central/sys/links/modbus';
      api.invokes['$key ▸ backup'] = [
        const VMap({'id': VStr('b3')}),
      ];
      s
        ..dispatchSync(OpenBackupAction(link: 'modbus'))
        ..dispatchSync(SetBackupFormAction(toggle: BackupSection.history))
        ..dispatchSync(SetBackupFormAction(historyDays: 7));

      await s.dispatchAndWait(CreateBackupAction());

      final call = invokes('backup').single;
      expect(call.key, key);
      expect(
        [for (final v in (call.args!['sections']! as VArray).v) (v as VStr).v],
        ['settings', 'data', 'history'],
      );
      expect(call.args!['history_days'], const VInt(7));
      expect(s.state.backups.job, 'b3');
    });

    test('the package goes in only for a link that runs one', () async {
      api
        ..children_['wy/central/sys/links'] = [
          Child('mock', NodeMeta()),
          Child('avg', NodeMeta()),
        ]
        ..metas['wy/central/sys/links/mock'] = NodeMeta(
          attr: {'driver': const VStr('mock')},
        )
        ..metas['wy/central/sys/links/avg'] = NodeMeta(
          attr: {'driver': const VStr('pkg:average')},
        );
      await s.dispatchAndWait(RetrieveLinksAction());

      s.dispatchSync(OpenBackupAction(link: 'mock'));
      expect(s.state.backups.chosen.unlock, {
        BackupSection.settings,
        BackupSection.data,
      });
      s.dispatchSync(OpenBackupAction(link: 'avg'));
      expect(s.state.backups.chosen.unlock, {
        BackupSection.settings,
        BackupSection.data,
        BackupSection.package,
      });
    });

    test('a refused backup fails the action and keeps the dialog', () async {
      api.errors['$_b ▸ create'] = WyrmException.of(
        Status.permissionDenied,
        'passphrase: backups.export_secrets is false',
      );
      s.dispatchSync(OpenBackupAction());

      final status = await s.dispatchAndWait(
        CreateBackupAction(passphrase: _secret),
      );

      expect(status.isCompletedFailed, isTrue);
      expect(s.state.backups.stage, BackupStage.choose);
      // The refusal names the option, never the passphrase.
      expect('${status.originalError}', isNot(contains(_secret)));
    });

    test('a download writes every part and checks the SHA-256', () async {
      final data = _bytes(250);
      api.answers['$_b/b1 ▸ download_part'] = _serve(data);
      final got = BytesBuilder();
      var closed = false;

      final status = await s.dispatchAndWait(
        DownloadBackupAction(
          'b1',
          part: 100,
          path: '/tmp/b1.wyrm-backup',
          sha256: sha256.convert(data).toString(),
          write: (p) async => got.add(p),
          onDone: () async => closed = true,
        ),
      );

      expect(status.isCompletedOk, isTrue);
      expect(got.toBytes(), data);
      expect(closed, isTrue);
      expect(s.state.backups.downloading, isNull);
      expect(s.state.backups.downloaded, 250);
      expect(s.state.backups.saved['b1'], '/tmp/b1.wyrm-backup');
    });

    test('a saved path belongs to its backup, not to the dialog', () async {
      // Review point 3: A's download ending while B's dialog is open must
      // not read as B's.
      final data = _bytes(10);
      api.answers['$_b/b1 ▸ download_part'] = _serve(data);
      s.dispatchSync(OpenBackupAction(job: 'b2'));
      await s.dispatchAndWait(
        DownloadBackupAction(
          'b1',
          path: '/tmp/b1',
          sha256: sha256.convert(data).toString(),
          write: (_) async {},
        ),
      );

      expect(s.state.backups.saved['b1'], '/tmp/b1');
      expect(s.state.backups.saved['b2'], isNull);
      // Opening another dialog forgets nothing of b1.
      s.dispatchSync(OpenBackupAction(job: 'b1'));
      expect(s.state.backups.saved['b1'], '/tmp/b1');
    });

    test('no hash to compare with: an error, nothing saved', () async {
      // Review point 2.
      api.answers['$_b/b1 ▸ download_part'] = _serve(_bytes(10));
      var done = false;
      var discarded = false;

      final status = await s.dispatchAndWait(
        DownloadBackupAction(
          'b1',
          path: '/tmp/b1',
          write: (_) async {},
          onDone: () async => done = true,
          onDiscard: () async => discarded = true,
        ),
      );

      expect(status.isCompletedFailed, isTrue);
      expect(done, isFalse);
      expect(discarded, isTrue);
      expect(s.state.backups.saved, isEmpty);
      expect(s.state.backups.downloading, isNull);
      // Not one part was asked for.
      expect(invokes('download_part'), isEmpty);
    });

    test('an empty hash in the dialog is read from the broker', () async {
      final data = _bytes(10);
      api
        ..answers['$_b/b1 ▸ download_part'] = _serve(data)
        ..initial['$_b/b1/sha256'] = [
          ValSample(
            '$_b/b1/sha256',
            Sample(VStr(sha256.convert(data).toString()), t: 1),
          ),
        ];

      final status = await s.dispatchAndWait(
        DownloadBackupAction('b1', path: '/tmp/b1', write: (_) async {}),
      );

      expect(status.isCompletedOk, isTrue);
      expect(s.state.backups.saved['b1'], '/tmp/b1');
    });

    test('a write error discards the file and ends the download', () async {
      // Review point 1: the partial file goes, the state is not left
      // "downloading", and the error leaves.
      final data = _bytes(300);
      api.answers['$_b/b1 ▸ download_part'] = _serve(data);
      var discarded = 0;
      var done = false;

      final status = await s.dispatchAndWait(
        DownloadBackupAction(
          'b1',
          part: 100,
          path: '/tmp/b1',
          sha256: sha256.convert(data).toString(),
          write: (_) async => throw const FileSystemException('disk full'),
          onDone: () async => done = true,
          onDiscard: () async => discarded++,
        ),
      );

      expect(status.isCompletedFailed, isTrue);
      expect(discarded, 1);
      expect(done, isFalse);
      expect(s.state.backups.downloading, isNull);
      expect(s.state.backups.downloaded, 0);
      expect(s.state.backups.saved, isEmpty);
    });

    test('a file that is not the backup is an error and is removed', () async {
      api.answers['$_b/b1 ▸ download_part'] = _serve(_bytes(50));
      var removed = false;

      final status = await s.dispatchAndWait(
        DownloadBackupAction(
          'b1',
          path: '/tmp/x',
          sha256: 'ab' * 32,
          write: (_) async {},
          onDone: () async => fail('a wrong file must not get its name'),
          onDiscard: () async => removed = true,
        ),
      );

      expect(status.isCompletedFailed, isTrue);
      expect(removed, isTrue);
      expect(s.state.backups.saved, isEmpty);
    });

    test('Cancel stops a download before its next part', () async {
      final data = _bytes(300);
      api.answers['$_b/b1 ▸ download_part'] = _serve(data);
      var removed = false;
      var parts = 0;

      final status = await s.dispatchAndWait(
        DownloadBackupAction(
          'b1',
          part: 100,
          path: '/tmp/x',
          sha256: sha256.convert(data).toString(),
          write: (_) async {
            if (++parts == 1) {
              s.dispatchSync(CancelDownloadAction());
            }
          },
          onDiscard: () async => removed = true,
        ),
      );

      expect(status.isCompletedOk, isTrue);
      expect(parts, 1);
      expect(removed, isTrue);
      expect(s.state.backups.saved, isEmpty);
    });

    test('remove and send call the backup', () async {
      live('b1', {'status': 'done'});
      api
        ..invokes['$_b/b1 ▸ remove'] = []
        ..invokes['$_b/b1 ▸ send'] = [
          const VMap({'to': VStr('files/s3/files/site/backups/x')}),
        ]
        ..children_['wy/central/downstream/files'] = [
          Child('s3', NodeMeta()),
          Child('status', NodeMeta()..ty = TypeCode.string),
        ];
      s
        ..dispatchSync(OpenBackupAction(job: 'b1'))
        ..dispatchSync(
          SetBackupFormAction(where: BackupPlace.store, sendLink: 'files'),
        );
      await s.dispatchAndWait(RetrieveSendConnectionsAction('files'));

      // The one connection of the link is the choice; a value is none.
      expect(s.state.backups.connections, ['s3']);
      expect(s.state.backups.sendConnection, 's3');

      s.dispatchSync(SetBackupFormAction(sendPath: ' nightly.wyrm-backup '));
      await s.dispatchAndWait(SendBackupAction('b1'));
      final args = invokes('send').single.args!;
      expect(args['link'], const VStr('files'));
      expect(args['connection'], const VStr('s3'));
      expect(args['path'], const VStr('nightly.wyrm-backup'));

      await s.dispatchAndWait(RemoveBackupAction('b1'));
      expect(invokes('remove').single.key, '$_b/b1');
    });
  });

  group('a backup or a send its plan blocks is refused by the action '
      'itself (audit 3 of #135, 2)', () {
    Future<void> refused(
      Future<ActionStatus> Function() run,
      String call,
    ) async {
      final status = await run();
      expect(status.isCompletedFailed, isTrue);
      final e = (status.originalError! as StudioException).error;
      expect((e.hint, e.call?.name), (const ErrorHint.stepBlocked(), call));
      expect(invokes(call), isEmpty);
    }

    test('a passphrase too short to seal anything', () async {
      s.dispatchSync(OpenBackupAction());
      await refused(
        () => s.dispatchAndWait(CreateBackupAction(passphrase: 'short')),
        'create',
      );
      // Back up, the dialog's action, starts nothing either
      await s.dispatchAndWait(BackUpAction(passphrase: 'short'));
      expect(invokes('create'), isEmpty);
      expect(s.state.backups.stage, BackupStage.choose);
    });

    test('to a file store with no connection chosen', () async {
      s
        ..dispatchSync(OpenBackupAction())
        ..dispatchSync(
          SetBackupFormAction(where: BackupPlace.store, sendLink: 'files'),
        );
      await refused(() => s.dispatchAndWait(CreateBackupAction()), 'create');
    });

    test('to a file store with the keys in it', () async {
      s
        ..dispatchSync(OpenBackupAction())
        ..dispatchSync(SetBackupFormAction(toggle: BackupSection.keys))
        ..dispatchSync(
          SetBackupFormAction(
            where: BackupPlace.store,
            sendLink: 'files',
            sendConnection: 's3',
          ),
        );
      await refused(
        () => s.dispatchAndWait(CreateBackupAction(passphrase: _secret)),
        'create',
      );
    });

    test('a kept backup whose step is not the send (#140)', () async {
      s
        ..dispatchSync(OpenBackupAction(job: 'b1'))
        ..dispatchSync(
          SetBackupFormAction(
            where: BackupPlace.store,
            sendLink: 'files',
            sendConnection: 's3',
          ),
        );
      // still being made
      live('b1', {'status': 'running'});
      await refused(() => s.dispatchAndWait(SendBackupAction('b1')), 'send');
      // being sent already
      live('b1', {'status': 'done', 'send_status': 'sending'});
      await refused(() => s.dispatchAndWait(SendBackupAction('b1')), 'send');
      // to this computer, not to a file store
      live('b1', {'send_status': null});
      s.dispatchSync(SetBackupFormAction(where: BackupPlace.computer));
      await refused(() => s.dispatchAndWait(SendBackupAction('b1')), 'send');
    });

    test('a kept backup: no connection, or the keys in it', () async {
      live('b1', {'status': 'done'});
      s
        ..dispatchSync(OpenBackupAction(job: 'b1'))
        ..dispatchSync(
          SetBackupFormAction(where: BackupPlace.store, sendLink: 'files'),
        );
      await refused(() => s.dispatchAndWait(SendBackupAction('b1')), 'send');

      // a backup with the keys is never sent, connection or not
      api.metas['$_b/b1'] = NodeMeta(
        attr: {
          'kind': const VStr('full'),
          'name': const VStr('central-2026-11-13-1540.wyrm-backup'),
          'sections': const VArray([VStr('control'), VStr('keys')]),
          'sealed': const VStr('passphrase'),
          'by': const VStr('user:admin'),
        },
      );
      await s.dispatchAndWait(RetrieveBackupsAction());
      s.dispatchSync(SetBackupFormAction(sendConnection: 's3'));
      await refused(() => s.dispatchAndWait(SendBackupAction('b1')), 'send');
      // one that is not kept at all
      await refused(() => s.dispatchAndWait(SendBackupAction('b9')), 'send');
    });
  });

  group("one intent, one action (the dialog's steps)", () {
    test('Back up leaves keys out when the passphrase cannot take them, '
        'then makes the backup', () async {
      api.invokes['$_b ▸ create'] = [
        const VMap({'id': VStr('b2')}),
      ];
      s
        ..dispatchSync(OpenBackupAction())
        ..dispatchSync(SetBackupFormAction(toggle: BackupSection.keys));
      expect(s.state.backups.chosen.contains(BackupSection.keys), isTrue);

      await s.dispatchAndWait(BackUpAction());

      final args = invokes('create').single.args!;
      expect(
        [for (final v in (args['sections']! as VArray).v) (v as VStr).v],
        isNot(contains('keys')),
      );
      expect(s.state.backups.stage, BackupStage.job);
    });

    test('to a file store the host names one link for: that link, and its '
        'connections read', () async {
      api.children_['wy/central/downstream/files'] = [Child('s3', NodeMeta())];
      s.dispatchSync(OpenBackupAction(job: 'b1'));

      await s.dispatchAndWait(ChangeBackupFormAction.where(BackupPlace.store));

      expect(s.state.backups.where, BackupPlace.store);
      expect(s.state.backups.sendLink, 'files');
      expect(s.state.backups.connections, ['s3']);
    });

    test('an estimate that ends under another dialog is dropped', () async {
      api.invokes['$_b ▸ estimate'] = [
        const VMap({
          'sections': VMap({'control': VInt(10)}),
        }),
      ];
      api.delays['$_b ▸ estimate'] = const Duration(milliseconds: 50);
      s.dispatchSync(OpenBackupAction());
      final estimate = s.dispatchAndWait(EstimateBackupAction());
      // closed, and the restore opened, before the answer
      await s.dispatchAndWait(CloseBackupAction());
      s.dispatchSync(OpenBackupAction(restore: true));
      await estimate;
      expect(s.state.backups.stage, BackupStage.restore);
      expect(s.state.backups.estimate, isEmpty);
    });
  });

  group('restore', () {
    Future<void> uploaded() async {
      api
        ..invokes['$_b ▸ restore_begin'] = [
          const VMap({
            'upload': VStr('u9'),
            'part_size': VInt(64),
            'max_part': VInt(16 << 20),
          }),
        ]
        ..invokes['$_b ▸ restore_part'] = [const VMap({})]
        ..invokes['$_b ▸ restore_abort'] = [];
      final data = _bytes(100);
      s.dispatchSync(OpenBackupAction(restore: true));
      await s.dispatchAndWait(
        UploadRestoreAction(
          name: 'plant.wyrm-backup',
          size: 100,
          read: (o, n) async => data.sublist(o, o + n),
        ),
      );
    }

    const check = VMap({
      'site': VStr('central'),
      'same_site': VBool(true),
      'created': VStr('2026-11-01T03:00:00Z'),
      'broker': VStr('0.1.0'),
      'sealed': VStr('passphrase'),
      'schemas': VMap({
        'registry': VMap({'backup': VInt(19), 'here': VInt(19)}),
      }),
      'sections': VMap({
        'control': VInt(1200),
        'keys': VInt(48),
        'history': VInt(9000),
        'links': VInt(300),
        'storage': VInt(20),
        'config': VInt(6),
      }),
      'keys': VStr('differ'),
      'keys_differ': VArray([VStr('secrets.bin')]),
      'control_opens_here': VBool(true),
      'links': VMap({'modbus': VStr('exists'), 'new1': VStr('new')}),
      'problems': VArray([]),
      'notes': VArray([VStr('a note')]),
    });

    test('the file goes up in parts and the check is read', () async {
      await uploaded();
      expect(s.state.backups.upload, 'u9');
      expect(s.state.backups.uploaded, 100);
      expect(s.state.backups.uploadName, 'plant.wyrm-backup');

      api.invokes['$_b ▸ restore_check'] = [check];
      await s.dispatchAndWait(CheckRestoreAction(passphrase: _secret));

      final args = invokes('restore_check').single.args!;
      expect(args['upload'], const VStr('u9'));
      expect(args['passphrase'], const VStr(_secret));
      final c = s.state.backups.check!;
      expect(c.sameSite, isTrue);
      expect(c.keys, RestoreKeys.differ);
      expect(c.sealed, BackupSealed.passphrase);
      expect(c.created, DateTime.utc(2026, 11, 1, 3));
      expect(c.sections[BackupSection.history], 9000);
      expect(c.keysDiffer, ['secrets.bin']);
      expect(c.schemas['registry'], const SchemaPair(backup: 19, here: 19));
      expect(c.links['modbus'], RestoreLinkState.exists);
      expect(c.links['new1'], RestoreLinkState.fresh);
      expect(c.notes, ['a note']);
      // History, keys and config are not ticked by themselves.
      expect(s.state.backups.chosen.unlock, {
        BackupSection.control,
        BackupSection.links,
        BackupSection.storage,
      });
      expect('${s.state}', isNot(contains(_secret)));
    });

    test('a failed upload gives the dialog back for another file', () async {
      // Review point 4.
      api
        ..invokes['$_b ▸ restore_begin'] = [
          const VMap({
            'upload': VStr('u9'),
            'part_size': VInt(64),
            'max_part': VInt(16 << 20),
          }),
        ]
        ..errors['$_b ▸ restore_part'] = WyrmException.of(
          Status.resourceExhausted,
          'no room for the upload',
        )
        ..invokes['$_b ▸ restore_abort'] = [];
      final data = _bytes(100);
      s.dispatchSync(OpenBackupAction(restore: true));

      final status = await s.dispatchAndWait(
        UploadRestoreAction(
          name: 'plant.wyrm-backup',
          size: 100,
          read: (o, n) async => data.sublist(o, o + n),
        ),
      );

      expect(status.isCompletedFailed, isTrue);
      expect('${status.originalError}', contains('no room for the upload'));
      expect(s.state.backups.uploadName, isNull);
      expect(s.state.backups.upload, isNull);
      expect(s.state.backups.uploaded, 0);
      expect(s.state.backups.stage, BackupStage.restore);
    });

    group('an answer Studio cannot read (studio-rules §8)', () {
      test('a check with a name it does not know shows no check', () async {
        await uploaded();
        for (final over in const <Map<String, Value>>[
          // none of these is read as `none`, the valid default it had
          {'keys': VStr('rotated')},
          {'sealed': VStr('hsm')},
          {
            'sections': VMap({'control': VInt(1200), 'flows': VInt(9)}),
          },
          {
            'links': VMap({'modbus': VStr('older')}),
          },
          {'same_site': VStr('yes')},
        ]) {
          api.invokes['$_b ▸ restore_check'] = [
            VMap({...check.v, ...over}),
          ];
          final status = await s.dispatchAndWait(CheckRestoreAction());

          expect(status.isCompletedFailed, isTrue, reason: '$over');
          final e = status.originalError! as StudioException;
          expect(
            e.error.hint,
            const ErrorHint.unreadable(UnreadablePart.answer),
            reason: '$over',
          );
          expect(e.error.call, const ErrorCall.named('restore_check'));
          // nothing to restore on: no check, nothing ticked
          expect(s.state.backups.check, isNull, reason: '$over');
          expect(s.state.backups.chosen, isEmpty, reason: '$over');
          expect(s.state.backups.stage, BackupStage.restore);
        }
      });

      test('an apply answered in another shape moves no stage', () async {
        await uploaded();
        api.invokes['$_b ▸ restore_check'] = [check];
        await s.dispatchAndWait(CheckRestoreAction());
        for (final answer in const <Value>[
          VNull(),
          // no mode: whether the broker restarts is not guessed
          VMap({
            'sections': VArray([VStr('control')]),
            'restart': VBool(true),
          }),
          VMap({'mode': VStr('merge'), 'restart': VBool(false)}),
          VMap({
            'mode': VStr('replace'),
            'sections': VArray([VStr('flows')]),
            'restart': VBool(true),
          }),
        ]) {
          api.invokes['$_b ▸ restore_apply'] = [answer];
          final status = await s.dispatchAndWait(ApplyRestoreAction());

          expect(status.isCompletedFailed, isTrue, reason: '$answer');
          expect(
            (status.originalError! as StudioException).error.hint,
            const ErrorHint.unreadable(UnreadablePart.answer),
          );
          expect(s.state.backups.stage, BackupStage.restore);
          expect(s.state.backups.result, isNull);
          expect(s.state.backups.staged, isEmpty);
        }
      });
    });

    group('after a replace', () {
      // Review point 5.
      Future<void> restarting() async {
        await uploaded();
        api
          ..invokes['$_b ▸ restore_check'] = [check]
          ..invokes['$_b ▸ restore_apply'] = [
            const VMap({
              'mode': VStr('replace'),
              'sections': VArray([VStr('control')]),
              'restart': VBool(true),
            }),
          ];
        await s.dispatchAndWait(CheckRestoreAction());
        s.dispatchSync(SetBackupFormAction(mode: RestoreMode.replace));
        await s.dispatchAndWait(ApplyRestoreAction());
        expect(s.state.backups.stage, BackupStage.restarting);
      }

      FollowRestoreAction follow() => FollowRestoreAction(
        lose: const Duration(milliseconds: 60),
        back: const Duration(milliseconds: 200),
        step: const Duration(milliseconds: 10),
      );

      List<Value> audit(String op, String detail) => [
        VArray([
          VMap({
            't': VInt(DateTime.now().microsecondsSinceEpoch),
            'op': VStr(op),
            'detail': VStr(detail),
          }),
        ]),
      ];

      Future<void> bounce() async {
        await Future<void>.delayed(const Duration(milliseconds: 20));
        s.dispatchSync(SetConnectedAction(false));
        await Future<void>.delayed(const Duration(milliseconds: 40));
        s.dispatchSync(SetConnectedAction(true));
      }

      test('the broker comes back and applied it', () async {
        await restarting();
        api.invokes['wy/central/sys/audit ▸ tail'] = audit(
          'restore_applied',
          'sections control',
        );
        final run = s.dispatchAndWait(follow());
        await bounce();
        await run;

        expect(s.state.backups.stage, BackupStage.applied);
        expect(s.state.backups.result, 'sections control');
      });

      test('the broker comes back and did not apply it', () async {
        await restarting();
        api.invokes['wy/central/sys/audit ▸ tail'] = audit(
          'restore_failed',
          'not applied, the state before it is in place: registry: bad chain',
        );
        final run = s.dispatchAndWait(follow());
        await bounce();
        await run;

        expect(s.state.backups.stage, BackupStage.notApplied);
        expect(s.state.backups.result, contains('bad chain'));
      });

      test('an old record of another restore is not this one', () async {
        await restarting();
        api.invokes['wy/central/sys/audit ▸ tail'] = [
          const VArray([
            VMap({
              't': VInt(1700000000000000),
              'op': VStr('restore_applied'),
              'detail': VStr('long ago'),
            }),
          ]),
        ];
        final run = s.dispatchAndWait(follow());
        await bounce();
        await run;

        expect(s.state.backups.stage, BackupStage.unknown);
      });

      test('a row of the audit Studio cannot read does not hide the '
          'record', () async {
        await restarting();
        api.invokes['wy/central/sys/audit ▸ tail'] = [
          VArray([
            const VStr('not a record'),
            VMap({
              't': VInt(DateTime.now().microsecondsSinceEpoch),
              'op': const VStr('restore_applied'),
              'detail': const VStr('sections control'),
            }),
            const VMap({'op': VInt(7)}),
          ]),
        ];
        final run = s.dispatchAndWait(follow());
        await bounce();
        await run;

        expect(s.state.backups.stage, BackupStage.applied);
      });

      test('a fault while the audit is read is not swallowed', () async {
        await restarting();
        api.answers['wy/central/sys/audit ▸ tail'] = (_) =>
            throw StateError('a fault in Studio');
        final run = s.dispatchAndWait(follow());
        await bounce();
        final status = await run;

        expect(status.isCompletedFailed, isTrue);
        expect(status.originalError, isA<StateError>());
        expect(s.state.backups.stage, BackupStage.restarting);
      });

      test('the broker does not come back: the session is lost', () async {
        await restarting();
        final run = s.dispatchAndWait(follow());
        await Future<void>.delayed(const Duration(milliseconds: 20));
        s.dispatchSync(SetConnectedAction(false));
        await run;

        expect(s.state.backups.stage, BackupStage.lost);
      });

      test('closing the dialog ends the watch', () async {
        await restarting();
        final run = s.dispatchAndWait(follow());
        await s.dispatchAndWait(CloseBackupAction());
        await run;

        expect(s.state.backups.stage, isNull);
      });
    });

    test('add sends only what add takes and reports what it did', () async {
      await uploaded();
      api
        ..invokes['$_b ▸ restore_check'] = [check]
        ..invokes['$_b ▸ restore_apply'] = [
          const VMap({
            'mode': VStr('add'),
            'done': VArray([VStr('link new1')]),
            'skipped': VArray([VStr('link modbus: exists')]),
            'restart': VBool(false),
          }),
        ];
      await s.dispatchAndWait(CheckRestoreAction());
      s.dispatchSync(SetBackupFormAction(acceptRights: true));

      await s.dispatchAndWait(ApplyRestoreAction());

      final args = invokes('restore_apply').single.args!;
      expect(args['mode'], const VStr('add'));
      expect(args['sections'], const VArray([VStr('links'), VStr('storage')]));
      expect(args['accept'], const VBool(true));
      expect(args['replace_keys'], isNull);
      expect(s.state.backups.stage, BackupStage.restored);
      expect(s.state.backups.result, contains('link new1'));
      expect(s.state.backups.result, contains('modbus: exists'));
    });

    test('replace with the keys restarts the broker', () async {
      await uploaded();
      api
        ..invokes['$_b ▸ restore_check'] = [check]
        ..invokes['$_b ▸ restore_apply'] = [
          const VMap({
            'mode': VStr('replace'),
            'sections': VArray([VStr('control'), VStr('keys')]),
            'restart': VBool(true),
          }),
        ];
      await s.dispatchAndWait(CheckRestoreAction(passphrase: _secret));
      s
        ..dispatchSync(SetBackupFormAction(mode: RestoreMode.replace))
        ..dispatchSync(SetBackupFormAction(toggle: BackupSection.keys))
        ..dispatchSync(SetBackupFormAction(toggle: BackupSection.links))
        ..dispatchSync(SetBackupFormAction(toggle: BackupSection.storage))
        ..dispatchSync(SetBackupFormAction(replaceKeys: true));

      await s.dispatchAndWait(ApplyRestoreAction(passphrase: _secret));

      final args = invokes('restore_apply').single.args!;
      expect(args['mode'], const VStr('replace'));
      expect(args['sections'], const VArray([VStr('control'), VStr('keys')]));
      expect(args['replace_keys'], const VBool(true));
      expect(args['passphrase'], const VStr(_secret));
      expect(s.state.backups.stage, BackupStage.restarting);

      // Closing drops the upload whatever came of the apply: a replace
      // took it already, and the broker answers an unknown one with no
      // error (#140).
      await s.dispatchAndWait(CloseBackupAction());
      expect(invokes('restore_abort').single.args!['upload'], const VStr('u9'));
      expect(s.state.backups.stage, isNull);
    });

    group('a restore its plan blocks is refused by the action itself '
        '(audit 3 of #135, 2)', () {
      // Whoever dispatches it: the dialog's locked button is not the guard.
      Future<void> refused(Future<ActionStatus> Function() run) async {
        final status = await run();
        expect(status.isCompletedFailed, isTrue);
        final e = (status.originalError! as StudioException).error;
        expect(
          (e.hint, e.call),
          (
            const ErrorHint.stepBlocked(),
            const ErrorCall.named('restore_apply'),
          ),
        );
        expect(invokes('restore_apply'), isEmpty);
        expect(s.state.backups.stage, BackupStage.restore);
      }

      test('the file step: no check without a file on the broker, no '
          'second file over one (leftover b of #135)', () async {
        s.dispatchSync(OpenBackupAction(restore: true));
        expect(restoreFilePlanOf(s.state.backups).step, RestoreFileStep.choose);
        // no file at all: a check dispatched directly is refused
        var status = await s.dispatchAndWait(CheckRestoreAction());
        expect(status.isCompletedFailed, isTrue);
        var e = (status.originalError! as StudioException).error;
        expect(
          (e.hint, e.call),
          (
            const ErrorHint.stepBlocked(),
            const ErrorCall.named('restore_check'),
          ),
        );
        expect(invokes('restore_check'), isEmpty);

        // a file still going up: the same
        api
          ..invokes['$_b ▸ restore_begin'] = [
            const VMap({
              'upload': VStr('u9'),
              'part_size': VInt(64),
              'max_part': VInt(16 << 20),
            }),
          ]
          ..invokes['$_b ▸ restore_part'] = [const VMap({})]
          ..delays['$_b ▸ restore_part'] = const Duration(milliseconds: 40);
        final data = _bytes(100);
        final up = s.dispatchAndWait(
          UploadRestoreAction(
            name: 'plant.wyrm-backup',
            size: 100,
            read: (o, n) async => data.sublist(o, o + n),
          ),
        );
        await Future<void>.delayed(const Duration(milliseconds: 10));
        final going = restoreFilePlanOf(s.state.backups);
        expect(
          (going.step, going.blocked, going.canRun),
          (
            RestoreFileStep.uploading,
            RestoreFileBlock.uploading,
            false,
          ),
        );
        status = await s.dispatchAndWait(CheckRestoreAction());
        expect(status.isCompletedFailed, isTrue);
        expect(invokes('restore_check'), isEmpty);
        await up;

        // the broker has it: the step is the check, and a second file is
        // refused before anything is sent
        final has = restoreFilePlanOf(s.state.backups);
        expect((has.step, has.canRun), (RestoreFileStep.check, true));
        final begun = invokes('restore_begin').length;
        status = await s.dispatchAndWait(
          UploadRestoreAction(
            name: 'other.wyrm-backup',
            size: 100,
            read: (o, n) async => data.sublist(o, o + n),
          ),
        );
        expect(status.isCompletedFailed, isTrue);
        e = (status.originalError! as StudioException).error;
        expect(
          (e.hint, e.call),
          (
            const ErrorHint.stepBlocked(),
            const ErrorCall.named('restore_begin'),
          ),
        );
        expect(invokes('restore_begin'), hasLength(begun));
        expect(s.state.backups.uploadName, 'plant.wyrm-backup');

        api.invokes['$_b ▸ restore_check'] = [check];
        await s.dispatchAndWait(CheckRestoreAction());
        expect(
          restoreFilePlanOf(s.state.backups).step,
          RestoreFileStep.restore,
        );
      });

      test('a file that is not checked', () async {
        await uploaded();
        await refused(() => s.dispatchAndWait(ApplyRestoreAction()));
      });

      test('a backup of another site', () async {
        await uploaded();
        api.invokes['$_b ▸ restore_check'] = [
          VMap({
            ...check.v,
            'site': const VStr('plant'),
            'same_site': const VBool(false),
          }),
        ];
        await s.dispatchAndWait(CheckRestoreAction());
        expect(s.state.backups.chosen, isNotEmpty);

        await refused(() => s.dispatchAndWait(ApplyRestoreAction()));
        // the dialog's own action is refused the same way
        final status = await s.dispatchAndWait(RestoreAction());
        expect(status.isCompletedOk, isTrue);
        expect(invokes('restore_apply'), isEmpty);
        expect(s.state.backups.stage, BackupStage.restore);
      });

      test("keys that are not this broker's, not confirmed", () async {
        await uploaded();
        api
          ..invokes['$_b ▸ restore_check'] = [check]
          ..invokes['$_b ▸ restore_apply'] = [
            const VMap({
              'mode': VStr('replace'),
              'sections': VArray([VStr('control'), VStr('keys')]),
              'restart': VBool(true),
            }),
          ];
        await s.dispatchAndWait(CheckRestoreAction(passphrase: _secret));
        s
          ..dispatchSync(SetBackupFormAction(mode: RestoreMode.replace))
          ..dispatchSync(SetBackupFormAction(toggle: BackupSection.keys));

        await refused(
          () => s.dispatchAndWait(ApplyRestoreAction(passphrase: _secret)),
        );

        // confirmed, the same dispatch goes
        s.dispatchSync(SetBackupFormAction(replaceKeys: true));
        await s.dispatchAndWait(ApplyRestoreAction(passphrase: _secret));
        expect(
          invokes('restore_apply').single.args!['replace_keys'],
          const VBool(true),
        );
      });

      test('nothing ticked that the mode takes', () async {
        await uploaded();
        api.invokes['$_b ▸ restore_check'] = [check];
        await s.dispatchAndWait(CheckRestoreAction());
        for (final t in s.state.backups.chosen) {
          s.dispatchSync(SetBackupFormAction(toggle: t));
        }
        await refused(() => s.dispatchAndWait(ApplyRestoreAction()));
      });

      test('a replace the check found problems for', () async {
        await uploaded();
        api.invokes['$_b ▸ restore_check'] = [
          VMap({
            ...check.v,
            'problems': const VArray([VStr('the registry is newer')]),
          }),
        ];
        await s.dispatchAndWait(CheckRestoreAction());
        s.dispatchSync(SetBackupFormAction(mode: RestoreMode.replace));
        await refused(() => s.dispatchAndWait(ApplyRestoreAction()));
      });
    });

    group('the upload once the apply was sent: closing drops it whatever '
        'came of the apply (#140; was audit 3 of #135, 6)', () {
      // The abort removes only the uploaded file, never what a restore did,
      // and the broker refuses nothing of it: an upload a replace took is
      // gone already, one an apply still reads goes when the apply ends.
      // Kept after a lost answer, it held one of the broker's two upload
      // places for an hour.
      Future<void> checked() async {
        await uploaded();
        api.invokes['$_b ▸ restore_check'] = [check];
        await s.dispatchAndWait(CheckRestoreAction());
      }

      test('an answer Studio cannot read', () async {
        await checked();
        api.invokes['$_b ▸ restore_apply'] = [const VNull()];

        final status = await s.dispatchAndWait(ApplyRestoreAction());
        expect(status.isCompletedFailed, isTrue);
        expect(s.state.backups.stage, BackupStage.restore);

        await s.dispatchAndWait(CloseBackupAction());
        expect(
          invokes('restore_abort').single.args!['upload'],
          const VStr('u9'),
        );
      });

      test('no answer at all: the same upload is tried again, and closing '
          'drops it', () async {
        await checked();
        api.errors['$_b ▸ restore_apply'] = WyrmException.of(
          Status.closed,
          'the session closed',
        );

        final status = await s.dispatchAndWait(ApplyRestoreAction());
        expect(status.isCompletedFailed, isTrue);
        expect(s.state.backups.upload, 'u9', reason: 'kept to try again');

        // tried again: the upload the broker holds, no second one
        api.errors.remove('$_b ▸ restore_apply');
        api.invokes['$_b ▸ restore_apply'] = [
          const VMap({
            'done': VArray([]),
            'skipped': VArray([]),
            'restart': VBool(false),
          }),
        ];
        await s.dispatchAndWait(ApplyRestoreAction());
        expect(
          [for (final c in invokes('restore_apply')) c.args!['upload']],
          [const VStr('u9'), const VStr('u9')],
        );
        expect(invokes('restore_begin'), hasLength(1));

        await s.dispatchAndWait(CloseBackupAction());
        expect(
          invokes('restore_abort').single.args!['upload'],
          const VStr('u9'),
        );
      });

      test('a refusal of the broker: nothing was applied, closing drops '
          'the upload', () async {
        await checked();
        api.errors['$_b ▸ restore_apply'] = WyrmException.of(
          Status.invalidParameter,
          'the passphrase is wrong',
        );

        final status = await s.dispatchAndWait(ApplyRestoreAction());
        expect(status.isCompletedFailed, isTrue);

        await s.dispatchAndWait(CloseBackupAction());
        expect(
          invokes('restore_abort').single.args!['upload'],
          const VStr('u9'),
        );
      });
    });

    test('a store change while the abort waits is kept (#140, review of '
        '#249)', () async {
      await uploaded();
      final gate = api.hold('$_b ▸ restore_abort');
      final closing = s.dispatchAndWait(CloseBackupAction());
      await Future<void>.delayed(Duration.zero);
      // closed at once, before the broker answers
      expect(s.state.backups.stage, isNull);
      expect(s.state.backups.upload, isNull);
      // a value arrives while the abort waits (a broker that restarts)
      live('b1', {'status': 'done'});
      gate.complete();
      await closing;
      expect(invokes('restore_abort'), hasLength(1));
      expect(s.state.live.values['$_b/b1/status']?.value.raw, 'done');
    });

    test('closing before the restore drops the upload', () async {
      await uploaded();

      await s.dispatchAndWait(CloseBackupAction());

      expect(invokes('restore_abort').single.args!['upload'], const VStr('u9'));
      expect(s.state.backups.upload, isNull);
    });
  });

  test('another site starts with none of this site (review point 6)', () async {
    s
      ..dispatchSync(OpenBackupAction())
      ..dispatchSync(OpenUpdateAction('modbus'))
      ..dispatchSync(OpenBrokerUpdateAction());
    expect(s.state.backups.exportSecrets, isTrue);

    await s.dispatchAndWait(ViewSiteAction('edge'));

    expect(s.state.updates.package, isNull);
    expect(s.state.brokerUpdate.stage, isNull);
    expect(s.state.backups.stage, isNull);
    expect(s.state.backups.exportSecrets, isFalse);
    expect(s.state.backups.sendLinks, isEmpty);
    expect(s.state.backups.sections, isEmpty);
    expect(s.state.backups.view, isEmpty);
  });

  test('the keys a shown screen watches move to the other site', () async {
    // Not reviewed, checked: `sys/backups/*/*` across a site switch.
    s.dispatchSync(
      WatchKeysAction(const ['wy/central/sys/backups/*/*', 'wy/central/sys/*']),
    );

    await s.dispatchAndWait(ViewSiteAction('edge'));

    expect(s.state.live.watched.keys.toSet(), {
      'wy/edge/sys/backups/*/*',
      'wy/edge/sys/*',
    });
    expect(
      api.calls.where((c) => c.op == 'subscribe').map((c) => c.key),
      contains('wy/edge/sys/backups/*/*'),
    );
    // The screen's onHide unwatches the keys of the site it is on now.
    s.dispatchSync(
      UnwatchKeysAction(const ['wy/edge/sys/backups/*/*', 'wy/edge/sys/*']),
    );
    expect(s.state.live.watched, isEmpty);
  });

  test('a log out forgets the three slices', () async {
    s
      ..dispatchSync(OpenBackupAction())
      ..dispatchSync(OpenUpdateAction('modbus'))
      ..dispatchSync(OpenBrokerUpdateAction());

    await s.dispatchAndWait(LogOutAction());

    expect(s.state.updates.package, isNull);
    expect(s.state.brokerUpdate.stage, isNull);
    expect(s.state.backups.sections, isEmpty);
  });

  group('a backup answered in a shape Studio cannot read', () {
    test('create without an id opens no job', () async {
      api.invokes['$_b ▸ create'] = [const VMap({})];
      s.dispatchSync(OpenBackupAction());

      final status = await s.dispatchAndWait(CreateBackupAction());

      expect(status.isCompletedFailed, isTrue);
      expect(
        (status.originalError! as StudioException).error.hint,
        const ErrorHint.unreadable(UnreadablePart.answer),
      );
      expect(s.state.backups.stage, BackupStage.choose);
      expect(s.state.backups.job, isNull);
    });

    test(
      'an estimate with a section it does not know shows no sizes',
      () async {
        api.invokes['$_b ▸ estimate'] = [
          const VMap({
            'sections': VMap({'control': VInt(1200), 'flows': VInt(9)}),
          }),
        ];
        s.dispatchSync(OpenBackupAction());

        await s.dispatchAndWait(EstimateBackupAction());

        expect(s.state.backups.estimate, isEmpty);
      },
    );

    test('a part without its bytes or its end saves nothing', () async {
      final written = <int>[];
      for (final part in <Map<String, Value>>[
        {
          'offset': const VInt(0),
          'size': const VInt(10),
          'eof': const VBool(true),
        },
        {
          'offset': const VInt(0),
          'size': const VInt(10),
          'data': VBytes(_bytes(10)),
        },
        {
          'offset': const VInt(5),
          'size': const VInt(10),
          'eof': const VBool(true),
          'data': VBytes(_bytes(10)),
        },
      ]) {
        api.invokes['$_b/b1 ▸ download_part'] = [VMap(part)];
        await expectLater(
          downloadParts(
            api,
            '$_b/b1',
            write: (data) async => written.addAll(data),
          ),
          throwsA(
            isA<StudioException>().having(
              (e) => e.error.hint,
              'hint',
              const ErrorHint.unreadable(UnreadablePart.answer),
            ),
          ),
          reason: '$part',
        );
      }
      expect(written, isEmpty);
    });

    test('restore_begin without a part size sends no byte', () async {
      api
        ..invokes['$_b ▸ restore_begin'] = [
          const VMap({'upload': VStr('u1')}),
        ]
        ..invokes['$_b ▸ restore_part'] = [const VMap({})];
      await expectLater(
        uploadParts(
          api,
          _b,
          size: 10,
          read: (o, n) async => _bytes(10).sublist(o, o + n),
        ),
        throwsA(isA<StudioException>()),
      );
      expect(
        api.calls.where((c) => c.op == 'invoke' && c.action == 'restore_part'),
        isEmpty,
      );
    });
  });

  group('Add a link ▸ From backup', () {
    test('the manifest of a link backup is read here', () {
      final r = checkBackup(_linkBackup());
      expect(
        r.checks.where((c) => c.result == PackageCheckResult.failed),
        isEmpty,
      );
      expect(r.name, 'modbus');
      expect(r.kind, LinkMode.process);
      // sealed for its site: whether it opens is known on the broker
      expect(
        r.checks.firstWhere((c) => c.finding is FindingSecrets),
        const PackageCheck(
          PackageFinding.secrets(BackupSealed.broker, 'plant'),
          result: PackageCheckResult.skipped,
        ),
      );
      expect(
        r.checks.map((c) => c.finding),
        containsAll([
          const PackageFinding.packageOfLink(
            name: 'modbus',
            version: '0.5.0',
            inFile: true,
          ),
          PackageFinding.sections(
            const [
              BackupSection.settings,
              BackupSection.data,
              BackupSection.package,
            ].lock,
          ),
          const PackageFinding.checkedAsNewLink(),
        ]),
      );
      expect(r.manifest, contains('"kind": "link"'));
    });

    test('what the check shows is typed: the link, and what is wrong with '
        'a manifest', () {
      final ok = checkBackup(_linkBackup());
      final link = ok.checks.firstWhere((c) => c.finding is FindingLink);
      expect(
        (link.finding as FindingLink).link,
        BackupLinkFacts(
          id: 'modbus',
          mode: LinkMode.process,
          driver: 'pkg:modbus',
          site: 'plant',
          broker: '0.1.0',
          created: DateTime.utc(2026, 11, 13, 15, 40),
        ),
      );

      // a seal Studio does not know is not "none in the file"
      final odd = checkBackup(_linkBackup(how: 'hsm'));
      final bad = odd.checks.last;
      expect(bad.result, PackageCheckResult.failed);
      expect(
        bad.finding,
        const PackageFinding.manifestProblem(
          ManifestProblem(
            fault: ManifestFault.unknownName,
            field: 'sealed.how',
            found: 'hsm',
          ),
          'manifest.json',
        ),
      );
      expect(odd.checks.where((c) => c.finding is FindingSecrets), isEmpty);
      expect(odd.name, isNull);
    });

    test('a broker backup and a file that is no zip fail the check', () {
      expect(
        checkBackup(_linkBackup(kind: 'full')).checks.last,
        const PackageCheck(
          PackageFinding.otherKind('full'),
          result: PackageCheckResult.failed,
        ),
      );
      expect(
        checkBackup(Uint8List.fromList([1, 2, 3])).checks.single.result,
        PackageCheckResult.failed,
      );
    });

    final file = _linkBackup(how: 'passphrase');
    Future<Uint8List> read(int o, int n) async =>
        file.sublist(o, (o + n).clamp(0, file.length));

    Future<void> picked() async {
      s
        ..dispatchSync(ChooseInstallSourceAction(InstallPath.backup))
        ..dispatchSync(
          SetSourceAction(
            InstallSource.backup(
              fileName: 'modbus.wyrm-link',
              size: file.length,
            ),
          ),
        );
      await s.dispatchAndWait(CheckPackageAction(backup: file));
    }

    test('Continue does not go on when the check found nothing', () async {
      // no source: the check has nothing to say
      s.dispatchSync(ChooseInstallSourceAction(InstallPath.custom));
      final status = await s.dispatchAndWait(ContinueInstallAction());

      expect(status.isCompletedFailed, isTrue);
      expect(
        (status.originalError! as StudioException).error.hint,
        const ErrorHint.checkNotRun(),
      );
      // not on Check with an empty list, which would read as "all fine"
      expect(s.state.linkInstall.step, InstallStep.choose);
      expect(s.state.linkInstall.checks, isEmpty);
    });

    test('a check of the package before is not read for the next one '
        '(#140)', () async {
      await picked();
      expect(s.state.linkInstall.checks, isNotEmpty);
      expect(s.state.linkInstall.manifest, isNotNull);

      // another source (here: none): what the check found goes with it
      s.dispatchSync(SetSourceAction(null));
      expect(s.state.linkInstall.checks, isEmpty);
      expect(s.state.linkInstall.manifest, isNull);
      expect(s.state.linkInstall.rights, isNull);
      final status = await s.dispatchAndWait(ContinueInstallAction());
      expect(status.isCompletedFailed, isTrue);
      expect(
        (status.originalError! as StudioException).error.hint,
        const ErrorHint.checkNotRun(),
      );
      expect(s.state.linkInstall.step, InstallStep.choose);

      // another method: the same
      await picked();
      expect(s.state.linkInstall.checks, isNotEmpty);
      s.dispatchSync(SetMethodAction(PackageMethod.url));
      expect(s.state.linkInstall.checks, isEmpty);
      expect(s.state.linkInstall.manifest, isNull);
    });

    test('a backup whose manifest nests without end: Check shows the '
        'failed check', () async {
      final deep = Archive()
        ..addFile(
          ArchiveFile.string(
            'manifest.json',
            '${'[' * 5000}${']' * 5000}',
          ),
        );
      final bytes = Uint8List.fromList(ZipEncoder().encode(deep));
      s
        ..dispatchSync(ChooseInstallSourceAction(InstallPath.backup))
        ..dispatchSync(
          SetSourceAction(
            InstallSource.backup(fileName: 'x.wyrm-link', size: bytes.length),
          ),
        );
      final status = await s.dispatchAndWait(
        ContinueInstallAction(
          file: HeldFile(
            read: (o, n) async => bytes.sublist(o, o + n),
            size: bytes.length,
          ),
        ),
      );

      expect(status.isCompletedOk, isTrue);
      expect(s.state.linkInstall.step, InstallStep.check);
      expect(
        s.state.linkInstall.checks.last,
        const PackageCheck(
          PackageFinding.manifestProblem(
            ManifestProblem(fault: ManifestFault.tooDeep),
            'manifest.json',
          ),
          result: PackageCheckResult.failed,
        ),
      );
    });

    test('the bytes of the file are in no state', () async {
      // Review point 7.
      await picked();
      final source = s.state.linkInstall.source! as InstallSourceBackup;
      expect(source.size, file.length);
      expect('${s.state.linkInstall}', isNot(contains('[80, 75')));
      expect('${s.state.linkInstall}'.length, lessThan(4000));
    });

    test('a file too large to read here is checked by the broker', () async {
      s
        ..dispatchSync(ChooseInstallSourceAction(InstallPath.backup))
        ..dispatchSync(
          SetSourceAction(
            const InstallSource.backup(
              fileName: 'big.wyrm-link',
              size: 1 << 31,
            ),
          ),
        );
      await s.dispatchAndWait(CheckPackageAction());

      expect(
        s.state.linkInstall.checks.single.result,
        PackageCheckResult.skipped,
      );
      expect(s.state.linkInstall.name, isNull);
    });

    test('the check names the link and its mode', () async {
      await picked();
      expect(s.state.linkInstall.name, 'modbus');
      expect(s.state.linkInstall.mode, LinkMode.process);
    });

    test('the file goes up in parts, then install_backup', () async {
      await picked();
      api
        ..invokes['$_b ▸ restore_begin'] = [
          const VMap({
            'upload': VStr('u5'),
            'part_size': VInt(128),
            'max_part': VInt(16 << 20),
          }),
        ]
        ..invokes['$_b ▸ restore_part'] = [const VMap({})]
        ..invokes['wy/central/sys/links ▸ install_backup'] = [
          const VMap({
            'success': VBool(true),
            'message': VStr('link modbus2 installed'),
          }),
        ]
        ..children_['wy/central/sys/links'] = [];
      s
        ..dispatchSync(SetNameAction('modbus2'))
        ..dispatchSync(SetAcceptRightsAction(true));

      await s.dispatchAndWait(
        InstallBackupAction(read: read, passphrase: _secret),
      );

      expect(invokes('restore_part').length, greaterThan(1));
      final args = invokes('install_backup').single.args!;
      expect(args['upload'], const VStr('u5'));
      expect(args['id'], const VStr('modbus2'));
      expect(args['accept'], const VBool(true));
      expect(args['passphrase'], const VStr(_secret));
      expect(s.state.linkInstall.phase, InstallPhase.done);
      expect(s.state.linkInstall.message, 'link modbus2 installed');
      expect('${s.state}', isNot(contains(_secret)));
    });

    test(
      'without accept the broker lists the rights and installs nothing',
      () async {
        await picked();
        api
          ..invokes['$_b ▸ restore_begin'] = [
            const VMap({
              'upload': VStr('u5'),
              'part_size': VInt(4 << 20),
              'max_part': VInt(16 << 20),
            }),
          ]
          ..invokes['$_b ▸ restore_part'] = [const VMap({})]
          ..invokes['wy/central/sys/links ▸ install_backup'] = [
            const VMap({
              'success': VBool(false),
              'message': VStr('modbus asks for: net 10.0.4.0/24'),
            }),
          ];

        await s.dispatchAndWait(InstallBackupAction(read: read));

        expect(invokes('install_backup').single.args!['accept'], isNull);
        expect(invokes('install_backup').single.args!['passphrase'], isNull);
        expect(s.state.linkInstall.phase, InstallPhase.failed);
        expect(s.state.linkInstall.message, contains('10.0.4.0/24'));
        // The upload of an install that was not made is dropped.
        expect(
          invokes('restore_abort').single.args!['upload'],
          const VStr('u5'),
        );
      },
    );

    test('a refused upload fails the install with the broker words', () async {
      await picked();
      api.errors['$_b ▸ restore_begin'] = WyrmException.of(
        Status.busy,
        'two uploads are open',
      );

      await s.dispatchAndWait(InstallBackupAction(read: read));

      expect(s.state.linkInstall.phase, InstallPhase.failed);
      expect(s.state.linkInstall.message, contains('two uploads are open'));
    });
  });
}
