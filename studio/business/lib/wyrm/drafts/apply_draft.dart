import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/draft.dart';
import 'package:models/draft_applied.dart';
import 'package:models/draft_change.dart';
import 'package:models/draft_fault.dart';
import 'package:models/draft_labels.dart';
import 'package:models/draft_state.dart';
import 'package:models/inbox_draft.dart';

import '../decode/draft.dart';
import '../decode/draft_texts.dart';
import '../decode/view_project.dart';
import '../views/new_view_project.dart';
import '../views/view_project.dart';

// What a draft makes of a view project (ADR 0058, amendment 2). One pure
// function for the checks, the preview, the differences and Accept, so what
// the person sees is what is written.

/// A view project as a draft meets it: its texts and its labels, from the
/// builder when it is open there, else from Studio's store.
final class DraftProject {
  const DraftProject({
    required this.id,
    required this.manifest,
    required this.docs,
    required this.labels,
  });

  final String id;

  /// The file name of the manifest among [docs].
  final String manifest;
  final IMap<String, String> docs;
  final DraftLabels labels;

  /// The pages the manifest names; none when it does not read.
  List<ManifestPage> get pages =>
      ManifestEdit.of(docs[manifest] ?? '')?.pages ?? const [];

  /// The text of the A2UI page [id]; null when there is none.
  String? page(String id) =>
      docs[pages.where((p) => p.id == id && !p.html).firstOrNull?.file ?? ''];
}

/// The manifest of [p] read; null when it does not read.
ViewProject? viewProjectIn(DraftProject p) {
  try {
    return viewProjectOf(p.docs[p.manifest] ?? '');
  } on FormatException {
    return null;
  }
}

/// What [applyDraft] found.
sealed class DraftResult {
  const DraftResult();
}

/// The draft fits: [next] is the project after it.
final class DraftMade extends DraftResult {
  const DraftMade(this.next, this.applied);

  final DraftProject next;

  /// What Undo needs.
  final DraftApplied applied;

  /// The draft leaves the project as it is.
  bool get changesNothing =>
      applied.after.isEmpty && applied.was == applied.labels;
}

/// The draft cannot be applied, whoever asks.
final class DraftBroken extends DraftResult {
  const DraftBroken(this.faults);

  final IList<DraftFault> faults;
}

/// The changes of [d] made from something that is not there any more: the
/// text was changed since, or what was new exists by now. By their places
/// in the draft; [now] is null when there is no such project.
ISet<int> staleChangesOf(Draft d, DraftProject? now) {
  String? hashOf(String? text) => text == null ? null : documentHash(text);
  return {
    for (final (i, c) in d.changes.indexed)
      if (switch (c) {
        ProjectDraftChange(:final base) =>
          base != hashOf(now?.docs[now.manifest]),
        PageDraftChange(:final base, :final page) =>
          base != hashOf(now?.page(page)),
        ArtifactDraftChange(:final base, :final file) =>
          base != hashOf(now?.docs[file]),
        // a flow is of no project: its editor compares the version
        FlowDraftChange() => false,
      })
        i,
  }.lock;
}

/// The project [now] (null: there is none) after the draft [d]. It does not
/// look at the bases: [staleChangesOf] does, on the same [now].
///
/// Everything is merged onto [now]: a page the draft does not name, a menu
/// it does not give and every permission of an HTML page stay as they are.
DraftResult applyDraft(Draft d, DraftProject? now) {
  final faults = <DraftFault>[];
  void bad(int? change, String text) =>
      faults.add(DraftFault(level: .bad, text: text, change: change));

  final id = d.project;
  final settings = d.changes.whereType<ProjectDraftChange>().firstOrNull;
  final at = d.changes.indexWhere((c) => c is ProjectDraftChange);
  final title = settings?.title?.trim();
  if (id == null) {
    return const DraftBroken(IListConst([]));
  }
  if (title != null && title.isEmpty) {
    bad(at, 'The title of the project is empty.');
  }
  if (now == null) {
    if (settings == null || title == null) {
      bad(
        settings == null ? null : at,
        'There is no project `$id`. A new one needs a change of the kind '
        '`project` with a `title`.',
      );
    } else if (!_newId.hasMatch(id) || viewerOwnPaths.contains(id)) {
      bad(null, '`$id` cannot name a new project: a-z, 0-9 and `-`.');
    }
  }
  final file = now?.manifest ?? '$id.project.json';
  final edit = ManifestEdit.of(
    now == null
        ? newManifestText(id: id, title: title ?? id)
        : now.docs[file] ?? '',
  );
  if (edit == null) {
    bad(null, 'The manifest of the project `$id` does not read.');
  }
  if (edit == null || faults.isNotEmpty) {
    return DraftBroken(faults.lock);
  }

  final docs = {...?now?.docs.unlock};
  final manifestBefore = edit.text;
  final fresh = <String>[];
  final artifacts = [...d.changes.whereType<ArtifactDraftChange>()];
  final replaced = {for (final a in artifacts) a.file};

  for (final (i, c) in d.changes.indexed) {
    if (c is! PageDraftChange) {
      continue;
    }
    final page = edit.pages.where((p) => p.id == c.page).firstOrNull;
    if (page != null && page.html) {
      bad(i, 'The page `${c.page}` is the HTML file `${page.file}`.');
      continue;
    }
    final was = page == null ? null : docs[page.file];
    final own = withOwnPermissions(c.doc, was: was, replaced: replaced);
    if (asksPermission(c.doc, own)) {
      bad(
        i,
        'The page asks for `allowWrites`. Only a person allows an HTML page '
        'to set values, in Studio.',
      );
    }
    if (page == null) {
      final doc = _freeName(c.page, docs);
      edit.addPage(c.page, title: c.title, doc: doc);
      fresh.add(c.page);
      docs[doc] = own;
    } else {
      edit.titled(c.page, c.title);
      docs[page.file] = own;
    }
  }
  for (final a in artifacts) {
    docs[a.file] = a.html;
    var placed = false;
    for (final p in edit.pages) {
      if (p.html && p.file == a.file) {
        edit.replaceArtifact(p.id, a);
        placed = true;
      } else if (!p.html) {
        final text = docs[p.file];
        if (text != null && placedArtifactsOf(text).contains(a.file)) {
          docs[p.file] = withArtifactDeclared(text, a);
          placed = true;
        }
      }
    }
    if (!placed) {
      final page = _freePage(a.file, {for (final p in edit.pages) p.id});
      edit.addArtifact(page, a);
      fresh.add(page);
    }
  }

  final pages = {for (final p in edit.pages) p.id};
  if (settings?.nav case final nav?) {
    final menu = menuOf(nav);
    for (final page in _pagesOf(menu)) {
      if (!pages.contains(page)) {
        bad(at, 'The menu names the page `$page`, which is not there.');
      }
    }
    edit.setMenu(nav);
  } else {
    fresh.forEach(edit.addToMenu);
  }
  if (settings?.home case final home?) {
    if (!pages.contains(home)) {
      bad(at, 'The first page `$home` is not there.');
    }
    edit.opensAt(home);
  }
  if (title != null) {
    edit.named(title);
  }
  final text = edit.text;
  if (now == null || text != manifestBefore) {
    docs[file] = text;
  }
  try {
    viewProjectOf(text);
  } on FormatException catch (e) {
    bad(null, 'The project does not read: ${e.message}');
  }
  if (faults.isNotEmpty) {
    return DraftBroken(faults.lock);
  }

  final was = now?.labels;
  final labels = DraftLabels(
    title: title ?? was?.title ?? id,
    description: settings?.description?.trim() ?? was?.description ?? '',
    tags: switch (settings?.tags) {
      final tags? => {
        for (final t in tags)
          if (t.trim().isNotEmpty) t.trim(),
      }.toIList(),
      null => was?.tags ?? const IListConst([]),
    },
    style: switch (settings?.style) {
      final style? => style.isEmpty ? null : style,
      null => was?.style,
    },
  );
  final before = now?.docs ?? const IMapConst<String, String>({});
  final touched = {
    for (final e in docs.entries)
      if (before[e.key] != e.value) e.key: e.value,
  };
  return DraftMade(
    DraftProject(id: id, manifest: file, docs: docs.lock, labels: labels),
    DraftApplied(
      project: id,
      manifest: file,
      after: {
        for (final e in touched.entries) e.key: documentHash(e.value),
      }.lock,
      labels: labels,
      before: {
        for (final name in touched.keys) name: ?before[name],
      }.lock,
      was: was,
    ),
  );
}

/// The project [now] as it was before [a] was applied; null when somebody
/// changed since what the draft had changed. The builder's own Undo may have
/// taken the texts or the labels back already.
DraftProject? undoDraft(DraftApplied a, DraftProject now) {
  final was = a.was;
  if (was == null || (now.labels != a.labels && now.labels != was)) {
    return null;
  }
  bool all(bool Function(String name) f) => a.after.keys.every(f);
  String? hash(String name) => switch (now.docs[name]) {
    final text? => documentHash(text),
    null => null,
  };
  final left = all((n) => hash(n) == a.after[n]);
  if (!left && !all((n) => now.docs[n] == a.before[n])) {
    return null;
  }
  return DraftProject(
    id: now.id,
    manifest: now.manifest,
    docs: now.docs
        .removeWhere((name, _) => a.after.containsKey(name))
        .addAll(a.before),
    labels: was,
  );
}

/// The labels that go with the texts [to] when the builder's Undo or Redo
/// leaves [from] for them: those of the accepted draft the step crosses, so
/// a name and tags go back with their page. Null when it crosses none, or
/// the labels are [now] others than the draft left.
DraftLabels? labelsAcross(
  Iterable<DraftApplied> accepted,
  DraftLabels now,
  IMap<String, String> from,
  IMap<String, String> to,
) {
  for (final a in accepted) {
    final was = a.was;
    if (was == null || was == a.labels) {
      continue;
    }
    bool after(IMap<String, String> docs) => a.after.entries.every(
      (e) => switch (docs[e.key]) {
        final text? => documentHash(text) == e.value,
        null => false,
      },
    );
    bool before(IMap<String, String> docs) =>
        a.after.keys.every((n) => docs[n] == a.before[n]);
    // labels alone: the step the draft took changed no text
    if (a.after.isEmpty && from != to) {
      continue;
    }
    if (now == a.labels && after(from) && before(to)) {
      return was;
    }
    if (now == was && before(from) && after(to)) {
      return a.labels;
    }
  }
  return null;
}

/// Whether [now] holds every text and the labels that [a] left: the write
/// of the project that [a] stands for was made.
bool leftBy(DraftApplied a, DraftProject? now) =>
    now != null &&
    now.labels == a.labels &&
    a.after.entries.every(
      (e) => switch (now.docs[e.key]) {
        final text? => documentHash(text) == e.value,
        null => false,
      },
    );

/// The draft [d] as it stands over the project [now], when Accept did not
/// end: a draft that waits and holds what it was about to write
/// ([InboxDraft.applied]) was kept so right before its project was written.
/// The project has it: it was accepted. It has not: it waits as before.
/// Any other draft is as it is.
InboxDraft settledOf(InboxDraft d, DraftProject? now) {
  final applied = d.applied;
  if (d.state != DraftState.waiting || applied == null) {
    return d;
  }
  return leftBy(applied, now)
      ? d.copyWith(state: DraftState.accepted)
      : d.copyWith(applied: null);
}

/// Whether [now] is still what [a] made of nothing: Undo may remove it.
bool stillAsMade(DraftApplied a, DraftProject now) =>
    a.was == null &&
    now.labels == a.labels &&
    now.docs.length == a.after.length &&
    now.docs.entries.every((e) => a.after[e.key] == documentHash(e.value));

final _newId = RegExp(r'^[a-z0-9][a-z0-9-]{0,63}$');

/// The file of a new page [id].
String _freeName(String id, Map<String, String> docs) {
  var name = '$id.a2ui.jsonl';
  for (var n = 2; docs.containsKey(name); n++) {
    name = '$id-$n.a2ui.jsonl';
  }
  return name;
}

/// The id of a new page of the HTML file [file].
String _freePage(String file, Set<String> taken) {
  final stem = file.substring(0, file.length - '.html'.length);
  var id = stem;
  for (var n = 2; taken.contains(id); n++) {
    id = '$stem-$n';
  }
  return id;
}

Iterable<String> _pagesOf(List<ViewNavDef> nav) sync* {
  for (final n in nav) {
    if (n.page case final page?) {
      yield page;
    }
    yield* _pagesOf(n.children);
  }
}
