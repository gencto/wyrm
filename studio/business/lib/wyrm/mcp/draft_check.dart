import 'dart:convert';

import 'package:models/draft.dart';
import 'package:models/draft_change.dart';
import 'package:models/draft_fault.dart';
import 'package:models/json_value.dart';
import 'package:models/view_check_level.dart';
import 'package:models/view_key_state.dart';
import 'package:models/view_project_content.dart';
import 'package:wyrm_client/wyrm_client.dart' show Perm;

import '../../redux/app_state.dart';
import '../artifacts/artifact_page.dart';
import '../artifacts/artifact_rules.dart';
import '../decode/draft.dart';
import '../decode/view_doc.dart';
import '../views/view_check.dart';
import '../views/view_project.dart';
import 'project_texts.dart';

/// The most faults one answer holds (`contracts/studio/calls.json`).
const maxFaults = 40;

/// Checks [draft] as far as this computer alone can tell: what it was made
/// from ([now], the texts of its project; null: there is no such project),
/// its pages against the catalog's [parts], and the person's rights on the
/// keys it names. Nothing is kept and no broker is asked, so whether a key
/// exists and what the engine says of a flow is not in the answer.
///
/// This is the one place `studio_draft_check` takes its faults from: the
/// inbox's own check (ADR 0058, part A) takes its place here.
List<DraftFault> checkDraft(
  Draft draft, {
  required SelectSite site,
  required SelectFlows flows,
  required Map<String, JsonMap> parts,
  required ViewProjectContent? now,
}) {
  final out = <DraftFault>[];
  final manifest = now == null ? null : manifestOf(now);
  for (final (i, change) in draft.changes.indexed) {
    void say(
      ViewCheckLevel level,
      String text, {
      String? at,
      String? part,
      String? key,
    }) => out.add(
      DraftFault(
        level: level,
        text: text,
        change: i,
        at: at == null ? null : 'changes[$i].$at',
        part: part,
        key: key,
      ),
    );
    void base(String? said, String? text) {
      final is_ = text == null ? null : documentHash(text);
      if (said == is_) {
        return;
      }
      say(.bad, switch ((said, is_)) {
        (null, _) => 'It exists already: read it and give its hash as `base`.',
        (_, null) => 'There is no such document: `base` is null for a new one.',
        _ => 'It changed since `base` was read: read it again.',
      }, at: 'base');
    }

    switch (change) {
      case ProjectDraftChange():
        base(change.base, now?.docs[now.manifest]);
        if (now == null && change.title == null) {
          say(.bad, 'A new project needs a `title`.', at: 'title');
        }
        final home = change.home;
        if (home != null && !_hasPage(draft, manifest, home)) {
          say(.bad, 'There is no page `$home`.', at: 'home');
        }
      case PageDraftChange():
        final had = manifest?.page(change.page);
        base(change.base, had == null ? null : now?.docs[had.doc]);
        if (had?.artifact != null) {
          say(.bad, 'This page is an HTML file: give a change `artifact`.');
        }
        final doc = parseViewDoc(change.doc);
        final keys = bindingsOf(doc).read;
        // Every key counts as found: only the rights on it are said here.
        final found = {for (final k in keys) k: const ViewKeyState.ok()};
        for (final c in checkView(doc, parts, found, site.grants.unlock)) {
          if (c.level != ViewCheckLevel.ok) {
            say(c.level, c.text, part: c.part, key: c.key);
          }
        }
      case ArtifactDraftChange():
        base(change.base, now?.docs[change.file]);
        if (!isArtifactFile(change.file)) {
          say(.bad, 'The name is not one like `plan.html`.', at: 'file');
        }
        switch (artifactFileFault(change.html)) {
          case .empty:
            say(.bad, 'It is empty.', at: 'html');
          case .tooLarge:
            say(.bad, 'It is larger than 1 MiB.', at: 'html');
          case .webRtc:
            say(.bad, 'It names `RTCPeerConnection`.', at: 'html');
          case .frame:
            say(.bad, 'It holds a frame.', at: 'html');
          case null:
        }
        for (final (all, writes) in [
          (change.reads, false),
          (change.writes, true),
        ]) {
          for (final p in all) {
            if (artifactPatternFault(p, writes: writes) case final fault?) {
              say(.bad, '`${shownPlain(p)}` allows nothing: $fault.', key: p);
            }
          }
        }
        if (change.writes.isNotEmpty) {
          say(
            .warn,
            'Setting values stays off until the person switches it on for '
            'this file.',
          );
        }
        for (final k in change.reads) {
          if (site.levelOn(k) < Perm.read) {
            say(.bad, 'You may not read `$k`.', key: k);
          }
        }
        for (final k in change.writes) {
          if (site.levelOn(k) < Perm.write) {
            say(.bad, 'You have no write right on `$k`.', key: k);
          }
        }
      case FlowDraftChange():
        final known = flows.table[change.id]?.version;
        if (known != null && known != change.base) {
          say(
            .bad,
            'Its version is $known: read that one first.',
            at: 'base',
          );
        }
        say(
          .warn,
          'Only its shape was checked here; the engine of the site checks a '
          'flow when it opens in the editor.',
        );
    }
  }
  if (now == null &&
      draft.project != null &&
      !draft.changes.any((c) => c is ProjectDraftChange)) {
    out.add(
      const DraftFault(
        level: ViewCheckLevel.bad,
        text:
            'There is no such project: a new one needs a change of the kind '
            '`project` with a `title`.',
        at: 'project',
      ),
    );
  }
  return out;
}

bool _hasPage(Draft draft, ViewProject? manifest, String page) =>
    manifest?.page(page) != null ||
    draft.changes.any((c) => c is PageDraftChange && c.page == page);

/// What [change] would change in [now], for the answer: whether the
/// document is new, and how many of its lines come and go.
Map<String, Object?> draftDifference(
  DraftChange change,
  ViewProjectContent? now,
) {
  final manifest = now == null ? null : manifestOf(now);
  String? doc(String? name) => name == null ? null : now?.docs[name];
  return switch (change) {
    ProjectDraftChange() => {
      'kind': 'project',
      'new': now == null,
      'sets': [
        if (change.title != null) 'title',
        if (change.description != null) 'description',
        if (change.tags != null) 'tags',
        if (change.style != null) 'style',
        if (change.home != null) 'home',
        if (change.nav != null) 'nav',
      ],
    },
    PageDraftChange(:final page) => {
      'kind': 'page',
      'page': page,
      ..._lines(doc(manifest?.page(page)?.doc), change.doc),
    },
    ArtifactDraftChange(:final file) => {
      'kind': 'artifact',
      'file': file,
      ..._lines(doc(file), change.html),
    },
    FlowDraftChange(:final id) => {
      'kind': 'flow',
      'id': id,
      'new': change.base == null,
    },
  };
}

/// Lines of [after] that [before] has not, and the other way round. A
/// page's messages are compared by what they say, not by their spaces.
Map<String, Object?> _lines(String? before, String after) {
  final left = <String, int>{};
  for (final l in const LineSplitter().convert(before ?? '')) {
    final k = _said(l);
    left[k] = (left[k] ?? 0) + 1;
  }
  var added = 0;
  for (final l in const LineSplitter().convert(after)) {
    final k = _said(l);
    final n = left[k] ?? 0;
    if (n == 0) {
      added++;
    } else {
      left[k] = n - 1;
    }
  }
  return {
    'new': before == null,
    'lines_added': added,
    'lines_removed': left.values.fold<int>(0, (a, b) => a + b),
  };
}

String _said(String line) {
  try {
    return jsonEncode(jsonDecode(line));
  } on FormatException {
    return line;
  }
}
