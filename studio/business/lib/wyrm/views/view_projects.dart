import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/view_project_content.dart';
import 'package:models/view_project_entry.dart';
import 'package:storage/storage.dart';

import '../../common/memo.dart';
import '../../redux/views/models/views_state.dart';
import '../decode/view_project.dart';
import 'view_now.dart';
import 'view_project.dart';

/// The projects Studio keeps (docs/studio.md §7.9), as the state lists
/// them: the first one kept first.
IList<ViewProjectEntry> projectEntriesOf(List<StoredProjectEntry> stored) => [
  for (final e in stored)
    ViewProjectEntry(
      id: e.id,
      title: e.title,
      created: DateTime.fromMicrosecondsSinceEpoch(e.createdUs, isUtc: true),
    ),
].lock;

/// The project the lab shows ([v]): its manifest and every document its
/// pages name. Null when the sample on screen has no project, or its
/// manifest does not read, or names a page whose document is not there.
ViewProjectContent? projectContentOf(ViewsState v) {
  final manifest = v.manifest ?? v.sample.sample?.project;
  final text = v.docs[manifest ?? ''];
  if (manifest == null || text == null) {
    return null;
  }
  final ViewProject project;
  try {
    project = viewProjectOf(text);
  } on FormatException {
    return null;
  }
  final docs = <String, String>{manifest: text};
  for (final p in project.pages) {
    final doc = v.docs[p.doc];
    if (doc == null) {
      return null;
    }
    docs[p.doc] = doc;
  }
  return ViewProjectContent(
    id: project.id.isEmpty ? v.sample.title : project.id,
    title: project.title.isEmpty ? v.sample.title : project.title,
    manifest: manifest,
    docs: docs.lock,
  );
}

final _lab = Memo<ViewProjectContent?>();

/// [projectContentOf] [v], kept while the texts and the sample stay the
/// same objects: a reader on every store change parses nothing.
ViewProjectContent? labProjectOf(ViewsState v) => _lab.of([
  v.docs,
  v.manifest,
  v.sample,
], () => projectContentOf(v));

/// [c] as the storage keeps it.
StoredProject storedOf(ViewProjectContent c) => StoredProject(
  id: c.id,
  title: c.title,
  manifest: c.manifest,
  docs: c.docs.unlock,
);

/// [s] as the state carries it.
ViewProjectContent contentOf(StoredProject s) => ViewProjectContent(
  id: s.id,
  title: s.title,
  manifest: s.manifest,
  docs: s.docs.lock,
);
