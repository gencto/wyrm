import 'package:models/view_project_content.dart';

import '../../dependencies.dart';
import '../../redux/app_state.dart';
import '../decode/view_project.dart';
import '../views/view_project.dart';
import '../views/view_projects.dart';

/// The texts of the kept project [id] as they are now: those in the
/// builder while it is open there (a draft is accepted into them), else
/// the ones kept. Null when no such project is kept.
Future<ViewProjectContent?> projectTexts(
  AppState state,
  AppDependencies deps,
  String id,
) async {
  final e = state.viewEditor;
  final manifest = e.manifest;
  if (e.project == id && manifest != null) {
    return ViewProjectContent(
      id: id,
      title: '',
      manifest: manifest,
      docs: e.docs,
    );
  }
  return switch (await deps.viewProjects.read(id)) {
    final kept? => contentOf(kept),
    null => null,
  };
}

/// The manifest of [c], read; null when it does not read.
ViewProject? manifestOf(ViewProjectContent c) {
  try {
    return viewProjectOf(c.docs[c.manifest] ?? '');
  } on FormatException {
    return null;
  }
}
