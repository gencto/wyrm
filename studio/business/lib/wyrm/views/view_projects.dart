import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/view_project_content.dart';
import 'package:models/view_project_entry.dart';
import 'package:models/view_project_meta.dart';
import 'package:models/view_version_entry.dart';
import 'package:storage/storage.dart';

import '../../common/memo.dart';
import '../../redux/views/models/views_state.dart';
import '../decode/artifact_decl.dart';
import '../decode/view_doc.dart';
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
      created: _utc(e.createdUs),
      tags: e.tags.lock,
      description: e.description,
      style: e.style,
      groups: e.groups.lock,
      legacyRoles: e.legacyRoles.lock,
      pages: e.pages.lock,
      changed: switch (e.changedUs) {
        final t? => _utc(t),
        null => null,
      },
      changedBy: e.changedBy,
      versions: [
        for (final v in e.versions)
          ViewVersionEntry(
            number: v.number,
            who: v.who,
            published: _utc(v.whenUs),
          ),
      ].lock,
      draftChanged: e.draftChanged,
      writes: e.writes,
      artifactsInBrowser: e.artifactsInBrowser ?? artifactsInBrowserDefault,
      withdrawn: e.withdrawn,
    ),
].lock;

DateTime _utc(int us) => DateTime.fromMicrosecondsSinceEpoch(us, isUtc: true);

/// [m] as the storage takes it: tags and groups trimmed, none twice.
StoredProjectMeta storedMetaOf(ViewProjectMeta m) => StoredProjectMeta(
  title: m.title.trim(),
  tags: _labels(m.tags),
  description: m.description.trim(),
  style: m.style,
  groups: _labels(m.groups),
  writes: m.writes,
  artifactsInBrowser: m.artifactsInBrowser,
);

List<String> _labels(Iterable<String> all) => {
  for (final t in all)
    if (t.trim().isNotEmpty) t.trim(),
}.toList();

/// The titles of the pages of [c]'s manifest; none when it does not read.
List<String> pageTitlesOf(ViewProjectContent c) {
  try {
    return [
      for (final p in viewProjectOf(c.docs[c.manifest] ?? '').pages) p.title,
    ];
  } on FormatException {
    return const [];
  }
}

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
    // The HTML files its parts show: one that is not there is a line of
    // the Checks tab, not the end of the project.
    for (final a in artifactsOf(
      p.artifact == null ? parseViewDoc(doc) : _none,
    ).values) {
      if (v.docs[a.file] case final file?) {
        docs[a.file] = file;
      }
    }
  }
  return ViewProjectContent(
    id: project.id.isEmpty ? v.sample.title : project.id,
    title: project.title.isEmpty ? v.sample.title : project.title,
    manifest: manifest,
    docs: docs.lock,
  );
}

final ViewDoc _none = parseViewDoc('');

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
