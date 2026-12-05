import 'package:async_redux/async_redux.dart';
import 'package:flutter/services.dart';
import 'package:models/view_project_meta.dart';
import 'package:models/view_project_template.dart';
import 'package:storage/storage.dart';

import '../../../wyrm/decode/view_project.dart';
import '../../../wyrm/views/new_view_project.dart';
import '../../../wyrm/views/view_projects.dart';
import '../../app_state.dart';
import '../../common/action.dart';

/// *New view* (docs/design/specs/views-builder.md): keeps a new project
/// named by [meta], started from [template], and picks it in the list. Its
/// id is made from the name and is not one a kept project has. Nothing
/// happens for a name that gives no id.
class CreateViewProjectAction extends Action with NonReentrant {
  CreateViewProjectAction(this.meta, {this.template = .empty, this.bundle});

  final ViewProjectMeta meta;
  final ViewProjectTemplate template;

  /// Where a template's documents are read from; the app's bundle when
  /// null.
  final AssetBundle? bundle;

  @override
  Future<AppState?> reduce() async {
    final title = meta.title.trim();
    final id = newViewProjectId(title, {for (final p in views.projects) p.id});
    if (id == null) {
      return null;
    }
    final docs = switch (template) {
      .empty => emptyViewProject(id: id, title: title),
      .demoPlant => await _demo(id, title),
    };
    final manifest = docs.keys.first;
    final nowUs = deps.clock().toUtc().microsecondsSinceEpoch;
    final project = StoredProject(
      id: id,
      title: title,
      manifest: manifest,
      docs: docs,
    );
    await deps.viewProjects.save(
      project,
      nowUs: nowUs,
      who: site.userName,
      pages: pageTitlesOf(contentOf(project)),
    );
    final list = await deps.viewProjects.setMeta(id, storedMetaOf(meta));
    return state.copyWith.views(
      projects: projectEntriesOf(list),
      selectedProject: id,
    );
  }

  /// The demo plant's project under the new id and name; the manifest
  /// first.
  Future<Map<String, String>> _demo(String id, String title) async {
    final from = bundle ?? rootBundle;
    const manifest = 'demo-plant.project.json';
    final text = await from.loadString('assets/views/$manifest');
    return {
      '$id.project.json': renamedViewManifest(text, id: id, title: title),
      for (final f in const ['demo-plant.a2ui.jsonl', 'demo-device.a2ui.jsonl'])
        f: await from.loadString('assets/views/$f'),
    };
  }
}
