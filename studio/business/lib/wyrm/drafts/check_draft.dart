import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/draft.dart';
import 'package:models/draft_fault.dart';
import 'package:models/draft_use.dart';
import 'package:models/grant.dart';
import 'package:models/json_value.dart';
import 'package:models/view_check.dart';
import 'package:models/view_check_level.dart';
import 'package:models/view_key_state.dart';
import 'package:wyrm_client/wyrm_client.dart' show Perm, Status;

import '../artifacts/artifact_check.dart';
import '../artifacts/artifact_rules.dart';
import '../decode/draft_uses.dart';
import '../decode/view_doc.dart';
import '../views/view_check.dart';
import '../views/view_project.dart';
import 'apply_draft.dart';
import 'draft_reach.dart';

/// The most keys of one draft Studio asks the broker about. A draft with
/// more is refused: a key that is not looked up is not checked against the
/// tree or the person's rights.
const maxDraftKeys = 200;

/// The pages of [made] the draft has a hand in: a page whose document,
/// declaration or HTML file is another one than in [now].
List<ViewPageDef> _touched(DraftProject? now, DraftProject made) {
  final was = now == null ? null : viewProjectIn(now);
  bool same(String file) => now?.docs[file] == made.docs[file];
  return [
    for (final page in viewProjectIn(made)?.pages ?? const <ViewPageDef>[])
      if (!same(page.doc) ||
          was?.page(page.id)?.artifact != page.artifact ||
          artifactsOn(made, page).values.any((a) => !same(a.file)))
        page,
  ];
}

/// The document of [page] with its parameters left in the keys
/// (`{device}`): such a key is not asked of the broker.
ViewDoc _docOf(DraftProject made, ViewPageDef page) => parseViewDoc(
  made.docs[page.doc] ?? '',
  params: {
    for (final e in page.params.entries) e.key: '${e.value}/{${e.key}}',
  },
);

/// What is asked of the broker before the check: the keys the pages read,
/// without those that hang on a page's parameter, and the stored queries of
/// their HTML files on the site [root].
Set<String> draftKeysOf(DraftProject? now, DraftProject made, String? root) => {
  for (final page in _touched(now, made)) ...[
    if (page.artifact == null)
      for (final k in bindingsOf(_docOf(made, page)).read)
        if (!k.contains('{')) k,
    for (final a in artifactsOn(made, page).values)
      for (final q in a.queries) ?draftQueryKey(q, root),
  ],
};

/// The node of the stored query [query] (`dql:<name>`) on the site [root];
/// null when it names none or no site is open.
String? draftQueryKey(String query, String? root) {
  final name = artifactQueryName(query);
  return name == null || root == null
      ? null
      : dqlQueryKey(root.split('/').last, name);
}

/// What is wrong with what [d] made of [now]: the checks of the builder on
/// each page the draft has a hand in and on each HTML file there, however
/// it got there, against Studio's own [catalog], what the broker said of
/// its keys ([tree]) and the person's [grants]. A page the draft leaves
/// alone is not looked at: an old fault there is not the author's.
IList<DraftFault> draftFaultsOf(
  Draft d,
  DraftProject? now,
  DraftProject made, {
  required Map<String, JsonMap> catalog,
  required Map<String, ViewKeyState> tree,
  required List<Grant> grants,
  required String? root,
}) {
  final out = <DraftFault>{};
  void add(ViewCheck f, int? change) {
    if (f.level != ViewCheckLevel.ok) {
      out.add(
        DraftFault(
          level: f.level,
          text: f.text,
          change: change,
          part: f.part,
          key: f.key,
        ),
      );
    }
  }

  for (final page in _touched(now, made)) {
    if (page.artifact == null) {
      final change = changeOf(d, page: page.id);
      for (final f in checkView(_docOf(made, page), catalog, tree, grants)) {
        add(f, change);
      }
      final uses = viewUsesOf(
        filledDocOf(made, page),
        page.id,
        paramNodesOf(page),
      );
      for (final MapEntry(key: part, value: text) in uses.faults.entries) {
        add(ViewCheck(level: .bad, text: text, part: part), change);
      }
    }
    for (final MapEntry(key: part, value: a) in artifactsOn(
      made,
      page,
    ).entries) {
      final change = changeOf(d, page: page.id, file: a.file);
      final at = part.isEmpty ? null : part;
      for (final f in checkArtifact(a, made.docs[a.file], grants, part: at)) {
        add(f, change);
      }
      for (final q in a.queries) {
        if (artifactQueryName(q) == null) {
          continue; // said by [checkArtifact]
        }
        if (_queryFault(q, draftQueryKey(q, root), tree, grants)
            case final f?) {
          add(
            ViewCheck(level: f.level, text: f.text, part: at, key: f.key),
            change,
          );
        }
      }
    }
  }
  final keys = draftKeysOf(now, made, root).length;
  if (keys > maxDraftKeys) {
    // The keys past the bound would go unchecked, and their author picks
    // which ones those are.
    out.add(
      DraftFault(
        level: .bad,
        text:
            'The draft reads $keys keys; Studio looks up at most '
            '$maxDraftKeys of one draft. Send fewer pages at a time.',
      ),
    );
  }
  return out.toIList();
}

ViewCheck? _queryFault(
  String query,
  String? key,
  Map<String, ViewKeyState> tree,
  List<Grant> grants,
) {
  if (key == null) {
    return ViewCheck(level: .warn, text: '`$query` was not looked up.');
  }
  if (tree[key]
      case ViewKeyStateRefused(
        :final status,
      )
      when status.known == Status.notFound) {
    return ViewCheck(
      level: .bad,
      text: '`$query` is not a stored query: `$key` does not exist.',
      key: key,
    );
  }
  if (levelOn(key, grants) < Perm.read) {
    return ViewCheck(
      level: .warn,
      text: 'You may not read the stored query `$query`.',
      key: key,
    );
  }
  return tree[key] is ViewKeyStateOk
      ? null
      : ViewCheck(
          level: .warn,
          text: '`$query` was not found out about: `$key` did not answer.',
          key: key,
        );
}

/// What is wrong with the keys of the flow change [change], [def], on the
/// site [root]: a field whose reach Studio cannot tell, and what of it the
/// person may not do. The compiler of the broker says the rest.
IList<DraftFault> flowReachFaultsOf(
  int change,
  JsonMap def,
  String root,
  List<Grant> grants,
) {
  final read = flowUsesOf(def, root);
  return [
    for (final e in read.faults.entries)
      DraftFault(level: .bad, text: e.value, change: change, part: e.key),
    for (final u in read.uses)
      if (levelOn(u.key, grants) < _need(u, root))
        DraftFault(
          level: .warn,
          text: 'You may not ${_verb(u)} `${u.key}`.',
          change: change,
          part: u.place,
          key: u.key,
        ),
  ].lock;
}

String _verb(DraftUse u) => switch (u.kind) {
  .read || .query => 'read',
  .load => 'load',
  .set || .command => 'set',
  .act => 'run `${u.action}` of',
};

/// The level the engine asks of who deploys (spec 06, step 9 and 7b): a
/// command on another site and `sys` there are for `config`; what a flow
/// placed there does on its own site is for read and write.
Perm _need(DraftUse u, String root) {
  final own = u.key.startsWith('$root/');
  return switch (u.kind) {
    .read || .query =>
      own || !RegExp(r'^wy/[^/]+/sys(/|$)').hasMatch(u.key)
          ? Perm.read
          : Perm.config,
    // no key of the tree
    .load => Perm.none,
    // what a placed flow commands on its site, its deployer holds at write
    // (ADR 0075, amendment 2026-12-23)
    .set ||
    .act ||
    .command => own || u.placed != null ? Perm.write : Perm.config,
  };
}
