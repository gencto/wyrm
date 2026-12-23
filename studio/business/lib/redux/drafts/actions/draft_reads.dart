import 'package:models/draft.dart';
import 'package:models/draft_change.dart';

import '../../../wyrm/calls.dart';
import '../../../wyrm/decode/draft_texts.dart';
import '../../../wyrm/drafts/apply_draft.dart';
import '../../../wyrm/drafts/draft_base.dart';
import '../../common/action.dart';

/// An action that reads what a draft of the inbox changes, as it is now.
mixin ReadsDraftBase on Action {
  /// The project [id] as the builder holds it; null when it is not open
  /// there.
  DraftProject? openProject(String? id) => builderProjectOf(
    state.viewEditor,
    id,
    views.projects.where((p) => p.id == id).firstOrNull,
  );

  /// The project [id], from the builder when it is open there; null when
  /// there is none.
  Future<DraftProject?> projectNow(String id) async {
    if (openProject(id) case final open?) {
      return open;
    }
    final kept = await deps.viewProjects.read(id);
    final list = await deps.viewProjects.list();
    final entry = list.where((e) => e.id == id).firstOrNull;
    // the builder may have opened it while the store was read
    return openProject(id) ??
        (kept == null || entry == null ? null : storedProjectOf(kept, entry));
  }

  /// The flow [id] of the site on screen, whose root is [root].
  Future<DraftBaseFlow> flowNow(String root, String id) async {
    // a flow that is not there has an empty history
    final def = newestDefOf(
      await askOne(deps.wyrm, '$root/dataflows/$id', 'history'),
    );
    return DraftBaseFlow(version: flowVersionOf(def), def: def);
  }

  /// What [d] changes, as it is now; null when it cannot be read (no site is
  /// open for a flow).
  Future<DraftBase?> baseOf(Draft d) async => switch (d.changes.firstOrNull) {
    FlowDraftChange(:final id) => switch (site.root) {
      final root? when deps.session != null => await flowNow(root, id),
      _ => null,
    },
    _ => DraftBaseProject(await projectNow(d.project ?? '')),
  };
}
