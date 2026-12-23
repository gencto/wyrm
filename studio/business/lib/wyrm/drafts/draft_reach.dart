import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/draft.dart';
import 'package:models/draft_change.dart';
import 'package:models/draft_use.dart';
import 'package:models/draft_use_kind.dart';
import 'package:models/json_value.dart';
import 'package:models/view_artifact.dart';

import '../artifacts/artifact_page.dart';
import '../decode/artifact_decl.dart';
import '../decode/draft_uses.dart';
import '../decode/view_doc.dart';
import '../views/view_project.dart';
import 'apply_draft.dart';

/// Everything the project [p] reads, sets and runs, wherever it is
/// written: Studio's parts, a part `Artifact`, a page that is an HTML
/// file, and the lists of the menu. One function for the project as it is
/// and as the draft makes it, so what the person is shown is what Accept
/// allows.
Set<DraftUse> projectUsesOf(DraftProject p) {
  final project = viewProjectIn(p);
  if (project == null) {
    return const {};
  }
  final uses = <DraftUse>{
    for (final node in project.listed) DraftUse(kind: .read, key: '$node/*'),
  };
  for (final page in project.pages) {
    final artifacts = artifactsOn(p, page);
    uses.addAll([
      for (final a in artifacts.values)
        ..._artifactUses(a, p.docs[a.file], page.id),
    ]);
    if (page.artifact == null) {
      uses.addAll(
        viewUsesOf(filledDocOf(p, page), page.id, paramNodesOf(page)).uses,
      );
    }
  }
  return uses;
}

/// The nodes the parameters of [page] stand for: any below the node the
/// manifest names (`ViewPageDef.safeParams` takes no other).
Iterable<String> paramNodesOf(ViewPageDef page) =>
    page.params.values.map((under) => '$under/**');

Map<String, String> _filled(ViewPageDef page) => {
  for (final e in page.params.entries) e.key: '${e.value}/**',
};

/// The document of [page] with every parameter at its widest.
ViewDoc filledDocOf(DraftProject p, ViewPageDef page) =>
    parseViewDoc(p.docs[page.doc] ?? '', params: _filled(page));

/// The HTML files on [page] with every parameter at its widest, by their
/// part; `''` for a page that is one.
Map<String, ViewArtifact> artifactsOn(DraftProject p, ViewPageDef page) =>
    switch (page.artifact) {
      final a? => {'': filledArtifact(a, _filled(page))},
      null => artifactsOf(filledDocOf(p, page)),
    };

Iterable<DraftUse> _artifactUses(
  ViewArtifact a,
  String? html,
  String page,
) sync* {
  DraftUse use(
    DraftUseKind kind,
    String key, {
    String? action,
    bool off = false,
  }) => DraftUse(
    kind: kind,
    key: key,
    action: action,
    place: page,
    file: a.file,
    off: off,
  );
  for (final k in a.reads) {
    yield use(.read, k);
  }
  for (final q in a.queries) {
    yield use(.query, q);
  }
  final off = !artifactMayWrite(a, html);
  for (final w in a.writes) {
    final at = w.lastIndexOf(_act);
    yield at < 0
        ? use(.command, w, off: off)
        : use(
            .act,
            w.substring(0, at),
            action: w.substring(at + _act.length),
            off: off,
          );
  }
}

const _act = '/~act/';

/// What a draft lets a project or a flow do that it did not do before.
final class DraftReach {
  const DraftReach({
    this.uses = const IListConst([]),
    this.maxperm,
    this.maxpermWas,
  });

  /// From [now] (null: there was none) to [made]: a use at a place that
  /// did not have it, and every use of an HTML file whose bytes are other
  /// ones, for it is other code that does it.
  factory DraftReach.ofProject(DraftProject? now, DraftProject made) {
    final was = now == null ? const <DraftUse>{} : projectUsesOf(now);
    bool same(String? file) =>
        file == null || now?.docs[file] == made.docs[file];
    return DraftReach(
      uses: _sorted([
        for (final u in projectUsesOf(made))
          if (!was.contains(u) || !same(u.file)) u,
      ]),
    );
  }

  /// From the definition [now] of the site [root] to [def].
  factory DraftReach.ofFlow(JsonMap? now, JsonMap def, String root) {
    final was = now == null ? const <DraftUse>{} : flowUsesOf(now, root).uses;
    return DraftReach(
      uses: _sorted(flowUsesOf(def, root).uses.difference(was)),
      maxperm: flowMaxpermOf(def),
      maxpermWas: now == null ? null : flowMaxpermOf(now),
    );
  }

  final IList<DraftUse> uses;

  /// The most the flow may do (`permissions.maxperm`), after and before.
  final String? maxperm;
  final String? maxpermWas;

  bool get maxpermChanges => maxperm != maxpermWas;

  static IList<DraftUse> _sorted(Iterable<DraftUse> all) =>
      ([...all]..sort((a, b) {
            final kind = a.kind.index.compareTo(b.kind.index);
            return kind != 0 ? kind : a.key.compareTo(b.key);
          }))
          .lock;
}

/// The change of [d] a page or a file of the project it made came from.
int? changeOf(Draft d, {String? page, String? file}) {
  int? at(bool Function(DraftChange) f) {
    final i = d.changes.indexWhere(f);
    return i < 0 ? null : i;
  }

  return at((c) => c is ArtifactDraftChange && c.file == file) ??
      at((c) => c is PageDraftChange && c.page == page);
}
