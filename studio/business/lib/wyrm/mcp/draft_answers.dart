import 'dart:convert';

import 'package:models/draft_change.dart';
import 'package:models/draft_fault.dart';
import 'package:models/draft_state.dart';
import 'package:models/inbox_draft.dart';
import 'package:models/view_check_level.dart';

import '../drafts/draft_base.dart';
import '../drafts/draft_checked.dart';

// What the draft tools answer with (ADR 0079).

/// The most faults one answer holds (`contracts/studio/calls.json`).
const maxFaults = 40;

/// The first [maxFaults] of [faults], those that refuse the draft before
/// the rest, and how many more there are.
Map<String, Object?> faultsSaid(Iterable<DraftFault> faults) => {
  'faults': [
    for (final f in [
      ...faults.where((f) => f.level == ViewCheckLevel.bad),
      ...faults.where((f) => f.level != ViewCheckLevel.bad),
    ].take(maxFaults))
      {
        'level': f.level.name,
        'text': f.text,
        'change': ?f.change,
        'at': ?f.at,
        'part': ?f.part,
        'key': ?f.key,
      },
  ],
  if (faults.length > maxFaults) 'more_faults': faults.length - maxFaults,
};

/// Where [d] stands, and what the person said of it.
Map<String, Object?> draftSaid(InboxDraft d) {
  final flow = switch (d.draft.changes.first) {
    FlowDraftChange(:final id) => id,
    _ => null,
  };
  return {
    'id': d.id,
    'title': d.draft.title,
    'project': ?d.draft.project,
    'flow': ?flow,
    'state': d.state.wire,
    'said': ?d.said,
    // Accept of a flow is not its deploy: the person presses that there
    if (flow != null && d.state == DraftState.accepted)
      'opened_in_editor': true,
  };
}

/// What each change of the draft would change; nothing when the draft or
/// what it changes was not read.
List<Map<String, Object?>> differencesSaid(DraftChecked checked) =>
    switch ((checked.draft, checked.base)) {
      (final draft?, final base?) => [
        for (final c in draft.changes) _difference(c, base),
      ],
      _ => const [],
    };

/// What [change] would change in [base], for the answer: whether the
/// document is new, and how many of its lines come and go. No
/// answer gives a `base`: that comes with the text it is of.
Map<String, Object?> _difference(DraftChange change, DraftBase base) {
  final now = switch (base) {
    DraftBaseProject(:final project) => project,
    DraftBaseFlow() => null,
  };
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
      ..._lines(now?.page(page), change.doc),
    },
    ArtifactDraftChange(:final file) => {
      'kind': 'artifact',
      'file': file,
      ..._lines(now?.docs[file], change.html),
    },
    FlowDraftChange(:final id) => {
      'kind': 'flow',
      'id': id,
      if (base case DraftBaseFlow(:final version)) 'new': version == 0,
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
