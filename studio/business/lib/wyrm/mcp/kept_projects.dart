import 'dart:convert';

import 'package:models/view_project_content.dart';
import 'package:models/view_project_entry.dart';

import '../../dependencies.dart';
import '../../redux/app_state.dart';
import '../artifacts/artifact_rules.dart' show isArtifactFile;
import '../views/view_project.dart';
import '../views/view_projects.dart';
import 'project_texts.dart';

/// A project of this computer as those who may read it are told of it.
final class KeptProject {
  KeptProject(this.entry, this._texts)
    : manifest = _texts == null ? null : manifestOf(_texts);

  final ViewProjectEntry entry;
  final ViewProjectContent? _texts;

  /// Its manifest; null when that does not read.
  final ViewProject? manifest;

  List<ViewPageDef> get pages => manifest?.pages ?? const [];

  /// Its HTML files, by name.
  Iterable<String> get files =>
      (_texts?.docs.keys ?? const <String>[]).where(isArtifactFile);

  /// How many bytes the document [name] is.
  int bytesOf(String name) => utf8.encode(_texts?.docs[name] ?? '').length;
}

/// The projects kept on this computer, each as it is now ([projectTexts]).
Future<List<KeptProject>> keptProjects(
  AppState state,
  AppDependencies deps,
) async => [
  for (final p in projectEntriesOf(await deps.viewProjects.list()))
    KeptProject(p, await projectTexts(state, deps, p.id)),
];
