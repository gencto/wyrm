import 'package:async_redux/async_redux.dart';

import '../../../wyrm/decode/kept_draft.dart';
import '../../app_state.dart';
import '../../common/action.dart';

/// Writes the inbox to Studio's store, one write after another: the drafts
/// [changed] with their texts, and which ones there are.
class KeepDraftsAction extends Action with Sequential {
  KeepDraftsAction(this.changed);

  final Set<String> changed;

  /// Its own queue: a view's saves do not wait for the inbox's.
  @override
  Object? sequentialKeyParams() => KeepDraftsAction;

  @override
  Future<AppState?> reduce() async {
    final d = state.drafts;
    await deps.drafts.write(
      next: d.next,
      ids: [for (final x in d.inbox) x.id],
      changed: {
        for (final x in d.inbox)
          if (changed.contains(x.id)) x.id: keptDraftText(x),
      },
    );
    return null;
  }
}
