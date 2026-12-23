import 'package:models/view_origin.dart';

import '../../../wyrm/decode/view_project.dart';
import '../../../wyrm/views/view_now.dart';
import '../../app_state.dart';
import '../../common/action.dart';
import 'sync_view_action.dart';

/// *Show* of the pasted JSONL. With *Project* off it is shown in place of
/// a sample. With *Project* on it edits the project on screen
/// (docs/studio.md §7.9): a manifest (`wyrm_views`) replaces the
/// project's manifest, any other text the document of the page on screen;
/// the page and the back stack stay when the page is still there. The
/// edit is the lab's until *Save to Studio*; a preview of the project
/// follows it.
class SetViewSourceAction extends Action with SyncsView {
  SetViewSourceAction(this.text);

  final String text;

  @override
  AppState? reduce() {
    final now = viewNow(state.views);
    final page = now.page;
    final manifest = views.manifest ?? views.sample.sample?.project;
    if (views.project && page != null && manifest != null) {
      final file = isViewManifestText(text) ? manifest : page.doc;
      // Only HTML takes the place of an HTML page.
      if (views.docs[file] == text ||
          (page.artifact != null &&
              file == page.doc &&
              !text.trimLeft().startsWith('<'))) {
        return null;
      }
      final docs = views.docs.add(file, text);
      final stays = file == page.doc || _keeps(text, now.place?.page);
      return synced(
        state.copyWith.views(
          docs: docs,
          stack: stays ? views.stack : const .empty(),
          result: null,
        ),
        reset: !stays,
      );
    }
    return synced(
      state.copyWith.views(
        sample: const ViewOrigin.pasted(),
        source: text,
        refine: '',
        project: false,
        stack: const .empty(),
        result: null,
      ),
      reset: true,
    );
  }

  /// Whether the manifest [text] still has the page [id] on screen.
  static bool _keeps(String text, String? id) {
    try {
      return id != null && viewProjectOf(text).page(id) != null;
    } on FormatException {
      return false;
    }
  }
}
