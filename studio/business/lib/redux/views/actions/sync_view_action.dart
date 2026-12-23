import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/view_artifact.dart';
import 'package:models/view_check.dart';

import '../../../wyrm/artifacts/artifact_check.dart';
import '../../../wyrm/decode/artifact_decl.dart';
import '../../../wyrm/views/view_check.dart';
import '../../../wyrm/views/view_now.dart';
import '../../app_state.dart';
import '../../common/action.dart';
import '../models/views_state.dart';

/// An action after which the bridge follows the document on screen again.
///
/// One intent, one state (studio-rules §9): the action returns its own
/// state through [synced], which runs the checks of the document and drops
/// the values of the last surface in the same state. Once that state is
/// in the store, `after` points the bridge at the document: it subscribes
/// what the document reads and closes the rest, and writes again what it
/// still holds. Nothing is dispatched for it.
mixin SyncsView on Action {
  var _follow = false;

  /// [next] with the checks of its document; with [reset] the surface is
  /// another one, so the values of the last one are dropped.
  AppState synced(AppState next, {required bool reset}) {
    _follow = true;
    final v = next.views;
    return next.copyWith.views(
      checks: viewChecksOf(v),
      data: reset ? const .empty() : v.data,
    );
  }

  @override
  void after() {
    super.after();
    if (_follow) {
      final now = viewNow(state.views);
      deps.viewBridge.sync(
        now.bindings,
        menu: now.project?.listed ?? const {},
        root: now.root,
      );
    }
  }
}

/// The checks of the document [v] shows, with what is known of its keys
/// now; the list held when nothing changed, so the state compares equal.
IList<ViewCheck> viewChecksOf(ViewsState v) {
  final now = viewNow(v);
  final grants = v.grants.unlock;
  List<ViewCheck> html(ViewArtifact a, [String? part]) => checkArtifact(
    a,
    v.docs[a.file],
    grants,
    part: part,
    siteWrites: v.artifactWrites,
  );
  final checks = switch (now.artifact) {
    final a? => html(a),
    null => [
      ...checkView(now.doc, v.catalog.unlock, v.keys.unlock, grants),
      for (final e in artifactsOf(now.doc).entries) ...html(e.value, e.key),
    ],
  }.lock;
  return checks == v.checks ? v.checks : checks;
}
