import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/view_origin.dart';
import 'package:models/view_place.dart';
import 'package:models/view_project_content.dart';

import '../../../wyrm/artifacts/artifact_rules.dart';
import '../../../wyrm/decode/view_doc.dart';
import '../../../wyrm/decode/view_project.dart';
import '../../../wyrm/views/view_project.dart';
import '../../app_state.dart';
import '../../common/action.dart';
import 'sync_view_action.dart';

/// The project a preview window shows, edited in the views lab of the main
/// engine (docs/studio.md §7.9): every document of [project] that reads
/// replaces the one shown, and a document that does not read leaves the
/// last good one in place. The page on screen and the back stack stay
/// while the manifest still has the page; else the project's home is
/// shown. Nothing happens for another project, or when nothing changed.
class UpdateViewProjectAction extends Action with SyncsView {
  UpdateViewProjectAction(this.project);

  final ViewProjectContent project;

  @override
  AppState? reduce() {
    if (views.sample case ViewOriginKept(:final id) when id == project.id) {
      return _update();
    }
    return null;
  }

  AppState? _update() {
    final old = views.docs;
    final text = project.docs[project.manifest];
    final reads = text != null && readsAsViewProject(text);
    final manifest = reads ? project.manifest : views.manifest;
    final docs = {
      ...old.unlockView,
      for (final MapEntry(key: file, value: text) in project.docs.entries)
        if (file == project.manifest
            ? reads
            : isArtifactFile(file) || _readsAsPage(text))
          file: text,
    }.lock;
    if (docs == old && manifest == views.manifest) {
      return null;
    }
    final read = _projectOf(docs[manifest ?? '']);
    // The pages still in the manifest; the place on screen when it is one.
    final stack = [
      for (final p in views.stack)
        if (read?.page(p.page) != null) p,
    ];
    final stays =
        views.stack.isEmpty ||
        (stack.isNotEmpty && stack.last == views.stack.last);
    return synced(
      state.copyWith.views(
        docs: docs,
        manifest: manifest,
        stack: stays ? stack.lock : const IListConst<ViewPlace>([]),
        result: null,
      ),
      reset: !stays,
    );
  }

  static ViewProject? _projectOf(String? text) {
    try {
      return text == null ? null : viewProjectOf(text);
    } on FormatException {
      return null;
    }
  }

  /// A page's document reads when it has messages and no line that is not
  /// one.
  static bool _readsAsPage(String text) {
    final doc = parseViewDoc(text);
    return !doc.isEmpty && doc.faults.isEmpty;
  }
}
