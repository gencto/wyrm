import 'package:models/view_origin.dart';

import '../../../wyrm/artifacts/artifact_rules.dart';
import '../../../wyrm/decode/artifact_decl.dart';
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
/// follows it. A pasted text brings no permission to write for an HTML
/// page (ADR 0058), and a pasted manifest, which says what a page's
/// parameters may be, takes back those of every page.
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
      final docs = switch (file) {
        _ when file == manifest =>
          views.docs
              .add(file, text)
              .map(
                (name, doc) => MapEntry(
                  name,
                  isArtifactFile(name) ? doc : withoutPermissions(doc),
                ),
              ),
        _ when isArtifactFile(file) => views.docs.add(file, text),
        _ => views.docs.add(file, withoutPermissions(text)),
      };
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
        source: withoutPermissions(text),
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
