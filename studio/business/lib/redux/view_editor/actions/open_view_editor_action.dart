import 'package:async_redux/async_redux.dart';
import 'package:fast_immutable_collections/fast_immutable_collections.dart';

import '../../../wyrm/views/view_editor.dart';
import '../../app_state.dart';
import '../../common/action.dart';
import '../../views/actions/site_writes.dart';
import '../models/view_editor_state.dart';

/// Opens the builder on the draft of the kept project [id], at its home
/// page. Nothing happens when the project is not kept.
class OpenViewEditorAction extends Action with NonReentrant, ReadsSiteWrites {
  OpenViewEditorAction(this.id);

  final String id;

  @override
  Future<AppState?> reduce() async {
    final kept = await deps.viewProjects.read(id);
    if (kept == null) {
      return null;
    }
    final docs = kept.docs.lock;
    final site = await siteWritesFor(docs);
    return state.copyWith
        .views(artifactWrites: site)
        .copyWith(
          viewEditor: ViewEditorState(
            project: id,
            manifest: kept.manifest,
            docs: docs,
            page: editorPagesOf(docs, kept.manifest).firstOrNull?.id,
          ),
        );
  }
}
