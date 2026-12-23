import 'package:logging/logging.dart';
import 'package:models/error_hint.dart';
import 'package:models/error_kind.dart';
import 'package:wyrm_client/wyrm_client.dart';

import '../../../wyrm/failures.dart';
import '../../../wyrm/session.dart';
import '../../app_state.dart';
import '../../common/action.dart';

/// Registers this Studio as the viewer server [name] at the gateway in use
/// (ADR 0078), for an administrator: a new key made here, the gateway's
/// record of it with [names] and the port of the share, a certificate of
/// the site's CA. A record this Studio already has there is replaced: its
/// names and port cannot be edited.
class RegisterViewerServerAction extends Action with WaitingAction {
  RegisterViewerServerAction({required this.name, required this.names});

  final String name;
  final List<String> names;

  static final _log = Logger('studio.viewer');

  @override
  Future<AppState?> reduce() async {
    final session = deps.session;
    if (session == null) {
      throw StudioException.hinted(
        ErrorKind.reach,
        const ErrorHint.notConnected(),
      );
    }
    final share = deps.viewerShare;
    final before = state.views.share.record;
    final info = await deps.login.info(session.base);
    if (info == null) {
      throw StudioException.hinted(
        ErrorKind.reach,
        const ErrorHint.gatewaySilent(),
        call: const .deed(.registerViewer),
      );
    }
    final request = share.newRequest();
    try {
      final made = await _add(session.viewers, request.csr, request.keySha256);
      // The site is in every message the key signs: the gateway's word,
      // over this session's own connection.
      await share.keep(made, site: info.site);
    } on WyrmException catch (e) {
      throw _refused(e);
    }
    if (before != null && before.id != state.views.share.record?.id) {
      try {
        await session.viewers.remove(before.id, before.name);
      } on WyrmException catch (e) {
        // the new record serves; the old one can be removed by any admin
        _log.warning('the old viewer server record: ${e.code ?? e.status}');
      }
    }
    return null;
  }

  Future<ViewerRegistered> _add(
    ViewerCalls viewers,
    String csr,
    String keySha256,
  ) async {
    Future<ViewerRegistered> add() => viewers.add(
      name: name,
      names: names,
      port: state.views.share.portSetting,
      csr: csr,
    );
    try {
      return await add();
    } on WyrmException catch (e) {
      if (e.viewerRefusal != .viewerExists) {
        rethrow;
      }
      // An earlier try whose answer was lost made a record of this key;
      // its names may differ, so it goes and the record is made again.
      for (final v in await viewers.list()) {
        if (v.keySha256 == keySha256) {
          await viewers.remove(v.id, v.name);
        }
      }
      return add();
    }
  }

  StudioException _refused(WyrmException e) => switch (e.viewerRefusal) {
    .nameRefused => StudioException.hinted(
      ErrorKind.input,
      ErrorHint.viewerNameRefused(e.facts.name ?? ''),
      call: const .deed(.registerViewer),
      thing: name,
    ),
    .tooManyViewers => StudioException.hinted(
      ErrorKind.busy,
      const ErrorHint.viewerTooMany(),
      call: const .deed(.registerViewer),
      thing: name,
    ),
    _ => StudioException.refused(
      e,
      call: const .deed(.registerViewer),
      thing: name,
      write: true,
    ),
  };
}
