// A draft of an assistant (ADR 0058, amendment 2) against the examples of
// the contract (`contracts/studio/`), which the agent link's tests read too.
import 'dart:convert';
import 'dart:io';

import 'package:business/wyrm/decode/draft.dart';
import 'package:business/wyrm/decode/kept_draft.dart';
import 'package:business/wyrm/decode/view_doc.dart';
import 'package:business/wyrm/decode/view_schema.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:models/draft_change.dart';
import 'package:models/draft_source.dart';
import 'package:models/inbox_draft.dart';
import 'package:models/studio_call_error.dart';
import 'package:models/studio_call_op.dart';
import 'package:models/view_check_level.dart';

String _file(String name) =>
    File('../../contracts/studio/$name').readAsStringSync();

Map<String, Object?> _json(String name) =>
    jsonDecode(_file(name)) as Map<String, Object?>;

Iterable<Map<String, Object?>> _examples(String kind) =>
    (_json('drafts.json')[kind]! as List).cast();

void main() {
  for (final e in _examples('good')) {
    test('reads: ${e['name']}', () {
      final read = draftOf(jsonEncode(e['draft']));
      expect(
        read,
        isA<DraftReadable>(),
        reason: read is DraftUnreadable ? '${read.faults}' : null,
      );
      final draft = (read as DraftReadable).draft;
      // written for the store and read again, it is the same draft
      expect((draftOf(draftText(draft)) as DraftReadable).draft, draft);
    });
  }

  for (final e in _examples('bad')) {
    test('is refused at ${e['at']}: ${e['name']}', () {
      final read = draftOf(jsonEncode(e['draft']));
      expect(read, isA<DraftUnreadable>());
      final faults = (read as DraftUnreadable).faults;
      expect([for (final f in faults) f.at], contains(e['at']));
      expect(faults.every((f) => f.level == ViewCheckLevel.bad), isTrue);
    });
  }

  test('every field at fault is named at once', () {
    final read = draftOf(
      '{"changes": [{"kind": "page", "page": "a b", "doc": 1}]}',
    );
    expect((read as DraftUnreadable).faults.map((f) => f.at), [
      'title',
      'changes[0].page',
      'changes[0].base',
      'changes[0].title',
      'changes[0].doc',
    ]);
    expect(draftOf('no'), isA<DraftUnreadable>());
    expect(draftOf('[]'), isA<DraftUnreadable>());
  });

  test('a page keeps the text a project keeps', () {
    final good = _examples('good').first['draft'];
    final draft = (draftOf(jsonEncode(good)) as DraftReadable).draft;
    final page = draft.changes.whereType<PageDraftChange>().single;
    expect(parseViewDoc(page.doc).faults, isEmpty);
    expect(page.doc.trim().split('\n'), hasLength(2));
  });

  test('the bounds and the names are those of the contract', () {
    final c = _json('calls.json');
    final b = c['bounds']! as Map<String, Object?>;
    expect(b['changes'], maxDraftChanges);
    expect(b['page'], maxDraftPage);
    expect(b['flow'], maxDraftFlow);
    expect(b['artifact'], maxDraftArtifact);
    expect(b['draft'], maxDraftBytes);
    expect(StudioCallOp.values.map((o) => o.wire), c['ops']);
    expect(StudioCallError.values.map((o) => o.wire), c['errors']);
  });

  test('a number that is not finite is refused where it is', () {
    // `1e999` reads as infinity, which no JSON writes back
    const page =
        '{"title": "t", "project": "p", "changes": [{"kind": "page", '
        '"page": "a", "base": null, "title": "A", '
        '"doc": [{"x": 1}, {"y": {"z": [0, -1e999]}}]}]}';
    const flow =
        '{"title": "t", "changes": [{"kind": "flow", "id": "f", '
        '"base": null, "def": {"nodes": {"a": {"gain": 1e999}}}}]}';
    for (final (text, at) in [
      (page, 'changes[0].doc[1].y.z[1]'),
      (flow, 'changes[0].def.nodes.a.gain'),
    ]) {
      final faults = (draftOf(text) as DraftUnreadable).faults;
      expect(
        [for (final f in faults) (f.at, f.change, f.level)],
        [
          (at, 0, ViewCheckLevel.bad),
        ],
      );
      expect(faults.single.text, contains('finite'));
      // a kept text with one does not read, and nothing is thrown
      expect(
        keptDraftOf(
          'd-1',
          jsonEncode({
            'draft': text,
            'source': {'link': 'agent', 'task': 't'},
            'received': 1,
            'state': 'waiting',
          }),
        ),
        isNull,
      );
    }
    expect(keptDraftOf('d-1', '{"draft": 7, "received": 1e999}'), isNull);
  });

  test('a draft as large as one may be reads again as Studio keeps it', () {
    Map<String, Object?> file(String name, String html) => {
      'kind': 'artifact',
      'file': name,
      'base': null,
      'title': 'T',
      'html': html,
      'reads': <String>[],
    };
    String text(int second) => jsonEncode({
      'title': 't',
      'project': 'p',
      'changes': [
        file('a.html', 'x' * maxDraftArtifact),
        file('b.html', 'y' * second),
        // written as the author likes: Studio writes it longer
        {
          'kind': 'page',
          'page': 'm',
          'base': null,
          'title': 'M',
          'doc': [
            {'n': 100},
          ],
        },
      ],
    }).replaceFirst('"n":100', '"n":1e2');
    final room = maxDraftBytes - utf8.encode(text(0)).length;
    final largest = text(room);
    expect(utf8.encode(largest).length, maxDraftBytes);
    final draft = (draftOf(largest) as DraftReadable).draft;
    final kept = keptDraftText(
      InboxDraft(
        id: 'd-1',
        draft: draft,
        source: const DraftSource.chat(link: 'agent', task: 't'),
        receivedUs: 1,
      ),
    );
    expect(keptDraftOf('d-1', kept)?.draft, draft);
    // the bound of what an author sends stands
    expect(draftOf(text(room + 1)), isA<DraftUnreadable>());
    // nothing is written that the author did not write
    final written = jsonDecode(draftText(draft)) as Map<String, Object?>;
    final first =
        (written['changes']! as List<Object?>).first! as Map<String, Object?>;
    expect(first.keys, isNot(contains('writes')));
    expect(first.keys, isNot(contains('queries')));
  });

  test('a text over its bound is refused', () {
    final big = 'x' * (maxDraftArtifact + 1);
    final read = draftOf(
      jsonEncode({
        'title': 't',
        'project': 'p',
        'changes': [
          {
            'kind': 'artifact',
            'file': 'a.html',
            'base': null,
            'title': 'a',
            'html': big,
            'reads': <String>[],
          },
        ],
      }),
    );
    expect((read as DraftUnreadable).faults.single.at, 'changes[0].html');
  });

  test('the hash is that of the text as UTF-8', () {
    expect(
      documentHash('ї'),
      'befd0ab3b4d0a26fce2f0edcae4e99c9c5dc00af9ca61c7faf5bfe4a4eb84736',
    );
  });

  test('the example of the contract is a page the catalog takes', () {
    final doc = parseViewDoc(_file('example.a2ui.jsonl'));
    expect(doc.faults, isEmpty);
    final parts = _json('catalog.json')['parts']! as Map<String, Object?>;
    final catalog = viewCatalogOf(parts.cast());
    for (final c in doc.components.values) {
      expect(partErrors(c, catalog['${c.raw['component']}']!), isEmpty);
    }
  });
}
