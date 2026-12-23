import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/draft.dart';
import 'package:models/draft_change.dart';
import 'package:models/draft_fault.dart';
import 'package:models/grant.dart';
import 'package:models/json_value.dart';
import 'package:models/view_check_level.dart';
import 'package:models/view_key_state.dart';
import 'package:wyrm_client/wyrm_client.dart' show Perm;

import '../decode/draft_texts.dart';
import '../decode/view_doc.dart';
import '../views/view_check.dart';
import '../views/view_project.dart';
import 'apply_draft.dart';

/// The most keys of one draft Studio asks the broker about; the rest are
/// not checked, and the draft says so.
const maxDraftKeys = 200;

/// The page [c] of the project [made] as it is checked: the parameters of
/// an existing page stand for any child of their node.
ViewDoc _docOf(DraftProject made, PageDraftChange c) => parseViewDoc(
  made.page(c.page) ?? '',
  params: {
    for (final e in _paramsOf(made, c.page).entries)
      e.key: '${e.value}/{${e.key}}',
  },
);

Map<String, String> _paramsOf(DraftProject made, String page) =>
    viewProjectIn(made)?.page(page)?.params ?? const {};

/// The keys the pages of [d] read, without those that hang on a page's
/// parameter: what is asked of the broker before the check.
Set<String> draftKeysOf(Draft d, DraftProject made) => {
  for (final c in d.changes.whereType<PageDraftChange>())
    for (final k in bindingsOf(_docOf(made, c)).read)
      if (!k.contains('{')) k,
};

/// What is wrong with the pages and files of [d], which made [made]: the
/// checks of the builder on each page it brings, against Studio's own
/// [catalog], what the broker said of its keys ([tree]) and the person's
/// [grants]; and the rules of each HTML file. Pages the draft does not
/// bring are not looked at: an old fault there is not the author's.
IList<DraftFault> draftFaultsOf(
  Draft d,
  DraftProject made, {
  required Map<String, JsonMap> catalog,
  required Map<String, ViewKeyState> tree,
  required List<Grant> grants,
}) {
  final out = <DraftFault>[];
  for (final (i, c) in d.changes.indexed) {
    switch (c) {
      case PageDraftChange():
        for (final f in checkView(_docOf(made, c), catalog, tree, grants)) {
          if (f.level != ViewCheckLevel.ok) {
            out.add(
              DraftFault(
                level: f.level,
                text: f.text,
                change: i,
                part: f.part,
                key: f.key,
              ),
            );
          }
        }
      case ArtifactDraftChange():
        out.addAll(_artifactFaults(i, c, grants));
      case ProjectDraftChange() || FlowDraftChange():
        break;
    }
  }
  if (draftKeysOf(d, made).length > maxDraftKeys) {
    out.add(
      const DraftFault(
        level: .warn,
        text: 'Only the first $maxDraftKeys keys were looked up in the tree.',
      ),
    );
  }
  return out.lock;
}

final _rtc = RegExp('RTCPeerConnection', caseSensitive: false);
final _frame = RegExp(
  r'<\s*(?:iframe|frame|frameset|object|embed|portal|fencedframe)\b',
  caseSensitive: false,
);

/// The rules of an HTML page (ADR 0058, amendment 1), and what of its
/// declaration the person may not do.
Iterable<DraftFault> _artifactFaults(
  int change,
  ArtifactDraftChange a,
  List<Grant> grants,
) sync* {
  DraftFault bad(String text) =>
      DraftFault(level: .bad, text: text, change: change);
  if (a.html.trim().isEmpty) {
    yield bad('`${a.file}` is empty.');
  }
  if (_rtc.hasMatch(a.html)) {
    yield bad('`${a.file}` names `RTCPeerConnection`: it is not drawn.');
  }
  if (_frame.hasMatch(a.html)) {
    yield bad('`${a.file}` holds a frame: it is not drawn.');
  }
  Iterable<DraftFault> patterns(IList<String> all, Perm need) sync* {
    for (final p in all) {
      if (p.contains('{')) {
        continue;
      }
      if (!p.startsWith('wy/')) {
        yield bad('`$p` is no key: it does not start with `wy/`.');
      } else if (levelOn(p.split('/~').first, grants) < need) {
        yield DraftFault(
          level: .warn,
          text: 'You may not ${need.wire} all of `$p`.',
          change: change,
          key: p,
        );
      }
    }
  }

  yield* patterns(a.reads, .read);
  yield* patterns(a.writes, .write);
}

/// What the draft would read and write that the project did not: the keys
/// of its pages and the declarations of its HTML files.
final class DraftReach {
  const DraftReach({this.reads = const {}, this.writes = const {}});

  factory DraftReach.of(Draft d, DraftProject? now, DraftProject made) {
    final (was, will) = (_reachOf(now), _reachOf(made));
    final files = d.changes.whereType<ArtifactDraftChange>();
    return DraftReach(
      reads: {
        ...will.reads,
        for (final a in files) ...a.reads,
      }.difference(was.reads),
      writes: {
        ...will.writes,
        for (final a in files) ...a.writes,
      }.difference(was.writes),
    );
  }

  final Set<String> reads;
  final Set<String> writes;
}

/// What the A2UI pages of [p] read and write.
DraftReach _reachOf(DraftProject? p) {
  final (reads, writes) = (<String>{}, <String>{});
  for (final page in p?.pages ?? const <ManifestPage>[]) {
    final text = p?.docs[page.file];
    if (page.html || text == null) {
      continue;
    }
    final b = bindingsOf(parseViewDoc(text));
    reads.addAll(b.keys);
    for (final t in b.templates) {
      reads.addAll([for (final r in t.rel) '${t.listKey}/*/$r']);
      writes.addAll([
        for (final r in t.targets)
          if (r.isEmpty) '${t.listKey}/*' else '${t.listKey}/*/$r',
      ]);
    }
    writes.addAll([
      for (final a in b.actions)
        if (a.kind != .open) ?a.key,
    ]);
  }
  return DraftReach(reads: reads, writes: writes);
}
