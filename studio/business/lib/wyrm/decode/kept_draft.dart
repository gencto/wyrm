import 'dart:convert';

import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/draft_applied.dart';
import 'package:models/draft_fault.dart';
import 'package:models/draft_labels.dart';
import 'package:models/draft_place.dart';
import 'package:models/draft_source.dart';
import 'package:models/draft_state.dart';
import 'package:models/inbox_draft.dart';
import 'package:models/view_check_level.dart';

import 'draft.dart';

// A draft of the inbox as Studio's store keeps it (`draftInbox/<id>`).

/// [d] as the text [keptDraftOf] reads.
String keptDraftText(InboxDraft d) => jsonEncode({
  'draft': draftText(d.draft),
  'source': switch (d.source) {
    ChatDraftSource(:final link, :final task) => {'link': link, 'task': task},
    ClientDraftSource(:final name, :final id) => {
      'client': name,
      'id': ?id,
    },
  },
  'received': d.receivedUs,
  'state': d.state.wire,
  'faults': [
    for (final f in d.faults)
      {
        'level': f.level.name,
        'text': f.text,
        'change': ?f.change,
        'part': ?f.part,
        'key': ?f.key,
      },
  ],
  'said': ?d.said,
  if (d.place case final p?) 'place': {'gateway': p.gateway, 'root': p.root},
  if (d.applied case final a?)
    'applied': {
      'project': a.project,
      'manifest': a.manifest,
      'after': a.after.unlock,
      'before': a.before.unlock,
      'labels': _labels(a.labels),
      if (a.was case final was?) 'was': _labels(was),
    },
});

/// The draft [id] kept as [text]; null when it does not read.
InboxDraft? keptDraftOf(String id, String text) {
  final Object? json;
  try {
    json = jsonDecode(text);
  } on FormatException {
    return null;
  }
  if (json is! Map<String, Object?>) {
    return null;
  }
  final draft = switch (json['draft']) {
    final String t => draftOf(t, kept: true),
    _ => null,
  };
  final source = switch (json['source']) {
    {'link': final String link, 'task': final String task} => DraftSource.chat(
      link: link,
      task: task,
    ),
    {'client': final String name} && final Map<String, Object?> m =>
      DraftSource.client(name: name, id: _text(m['id'])),
    _ => null,
  };
  return switch ((draft, source, json['received'], json['state'])) {
    (
      DraftReadable(:final draft),
      final source?,
      final int received,
      final String state,
    ) =>
      switch (DraftState.fromWire(state)) {
        final state? => InboxDraft(
          id: id,
          draft: draft,
          source: source,
          receivedUs: received,
          state: state,
          faults: [
            if (json['faults'] case final List<Object?> all)
              for (final f in all) ?_fault(f),
          ].lock,
          said: _text(json['said']),
          place: switch (json['place']) {
            {'gateway': final String gateway, 'root': final String root} =>
              DraftPlace(gateway: gateway, root: root),
            _ => null,
          },
          applied: _applied(json['applied']),
        ),
        null => null,
      },
    _ => null,
  };
}

String? _text(Object? v) => v is String ? v : null;

DraftFault? _fault(Object? v) => switch (v) {
  {'level': final String level, 'text': final String text} => DraftFault(
    level: level == ViewCheckLevel.bad.name ? .bad : .warn,
    text: text,
    change: switch (v['change']) {
      final int i => i,
      _ => null,
    },
    part: _text(v['part']),
    key: _text(v['key']),
  ),
  _ => null,
};

DraftApplied? _applied(Object? v) => switch (v) {
  {
    'project': final String project,
    'manifest': final String manifest,
    'after': final Map<String, Object?> after,
    'before': final Map<String, Object?> before,
    'labels': final Object? labels,
  } =>
    switch (_labelsOf(labels)) {
      final labels? => DraftApplied(
        project: project,
        manifest: manifest,
        after: _texts(after),
        before: _texts(before),
        labels: labels,
        was: _labelsOf(v['was']),
      ),
      null => null,
    },
  _ => null,
};

IMap<String, String> _texts(Map<String, Object?> m) => {
  for (final MapEntry(:key, :value) in m.entries)
    if (value is String) key: value,
}.lock;

Map<String, Object?> _labels(DraftLabels l) => {
  'title': l.title,
  'description': l.description,
  'tags': l.tags.unlock,
  'style': ?l.style,
};

DraftLabels? _labelsOf(Object? v) => switch (v) {
  {
    'title': final String title,
    'description': final String description,
    'tags': final List<Object?> tags,
  } =>
    DraftLabels(
      title: title,
      description: description,
      tags: tags.whereType<String>().toIList(),
      style: _text(v['style']),
    ),
  _ => null,
};
