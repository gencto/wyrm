import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/error_hint.dart';
import 'package:models/error_kind.dart';
import 'package:models/view_project_entry.dart';
import 'package:wyrm_client/wyrm_client.dart';

import '../../../wyrm/failures.dart';
import '../../../wyrm/session.dart';
import '../../../wyrm/views/view_projects.dart';
import '../../../wyrm/views/viewer_cut.dart';
import '../../app_state.dart';
import '../../common/action.dart';

/// *Open in browser* on a published project (ADR 0057): the system browser
/// opens the project on this computer without another log-in. It gets a
/// session for this project alone, asked of the gateway (ADR 0078); only a
/// gateway that says it has none of these gets Studio's own handed over.
/// A session that cannot be had is said, and nothing is opened.
///
/// The published pages may run actions such a session does not serve: they
/// are put in `unservedActions` and nothing is opened, until the person
/// goes on ([anyway]). Nothing happens while the views are not shared, the
/// project is not published, or nobody is logged in.
class OpenViewInBrowserAction extends Action {
  OpenViewInBrowserAction(this.id, {this.anyway = false});

  final String id;

  /// The person knows what does not run there.
  final bool anyway;

  @override
  Future<AppState?> reduce() async {
    final entry = state.views.projects.where((p) => p.id == id).firstOrNull;
    final session = deps.session;
    final version = entry?.published;
    if (entry == null ||
        version == null ||
        entry.withdrawn ||
        session == null ||
        state.views.share.port == null) {
      return null;
    }
    final info = await deps.login.info(session.base);
    if (info == null) {
      // Not "a gateway without them": Studio's own session stays here.
      throw StudioException.hinted(
        ErrorKind.reach,
        const ErrorHint.gatewaySilent(),
        call: const .deed(.openInBrowser),
        thing: entry.title,
      );
    }
    final GatewaySession held;
    if (info.features.viewerSession) {
      final kept = await deps.viewProjects.readVersion(id, version.number);
      if (kept == null) {
        return null;
      }
      final scope = viewerCutOf(
        contentOf(kept),
        artifacts: entry.artifactsInBrowser,
      );
      final writes = entry.writes && scope.commands;
      if (writes && !anyway && scope.unserved.isNotEmpty) {
        return state.copyWith.views(unservedActions: scope.unserved);
      }
      held = await _cut(session, entry, scope, writes: writes);
    } else if (handoffOf(session)?.held case final own?) {
      held = own;
    } else {
      return null;
    }
    // Another log-in, or Studio locked meanwhile: nothing leaves it.
    if (!identical(deps.session, session) || state.device.locked) {
      return null;
    }
    // Never the link itself: it would stand among the arguments of the
    // browser's process, which other users of the computer can read.
    if (deps.viewerShare.openPage(id, held) case final page?) {
      await deps.webBrowser.open(page);
    }
    return state.views.unservedActions.isEmpty
        ? null
        : state.copyWith.views(unservedActions: const IListConst([]));
  }

  Future<GatewaySession> _cut(
    WyrmSession session,
    ViewProjectEntry entry,
    ViewerCut scope, {
    required bool writes,
  }) async {
    final hint = switch (scope.tooWide) {
      final key? => ErrorHint.viewKeyTooWide(key),
      _ when scope.keys.isEmpty => const ErrorHint.viewReadsNothing(),
      _ when scope.keys.length > viewerCutKeys => ErrorHint.viewTooManyKeys(
        count: scope.keys.length,
        most: viewerCutKeys,
      ),
      _ => null,
    };
    if (hint != null) {
      throw StudioException.hinted(
        ErrorKind.input,
        hint,
        call: const .deed(.openInBrowser),
        thing: entry.title,
      );
    }
    try {
      return await session.viewers.cut(
        project: id,
        keys: scope.keys,
        write: writes,
      );
    } on WyrmException catch (e) {
      throw StudioException.refused(
        e,
        call: const .deed(.openInBrowser),
        thing: entry.title,
      );
    }
  }
}
