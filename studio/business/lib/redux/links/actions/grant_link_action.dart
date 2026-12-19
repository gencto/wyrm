import 'package:async_redux/async_redux.dart';
import 'package:wyrm_client/wyrm_client.dart';

import '../../../wyrm/calls.dart';
import '../../app_state.dart';
import '../../common/action.dart';
import 'retrieve_links_action.dart';

/// `sys/links/<id>` ▸ `grant {path, level}` (config): read or write outside
/// the link's own branch (ADR 0013); `none` takes a grant back. Once it
/// went through, [then] (when given) makes the read of the screen that
/// shows the link's grants (Sites, for an output), a new one per run (a
/// retry runs it again).
class GrantLinkAction extends Action with WaitingAction {
  GrantLinkAction(
    this.id, {
    required this.path,
    required this.level,
    this.then,
  });

  @override
  Action again() => GrantLinkAction(id, path: path, level: level, then: then);

  @override
  Action reload() => RetrieveLinksAction();

  final String id;
  final String path;
  final Perm level;
  final ReduxAction<AppState> Function()? then;

  @override
  Future<AppState?> reduce() async {
    await invokeAll(
      deps.wyrm,
      '${site.root}/sys/links/$id',
      'grant',
      Value.from({'path': path, 'level': level.wire}),
    );
    if (then case final next?) {
      await dispatchAndWait(next());
    }
    return null;
  }
}
