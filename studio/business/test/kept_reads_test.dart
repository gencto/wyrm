// What a picture of a proposed page may read: only what the kept pages of
// its project read already (ADR 0079).
import 'dart:convert';

import 'package:business/wyrm/decode/view_doc.dart';
import 'package:business/wyrm/drafts/apply_draft.dart';
import 'package:business/wyrm/drafts/kept_reads.dart';
import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:models/draft_labels.dart';

import 'support/drafts.dart';

const _t = 'wy/plant/downstream/m';

Map<String, Object?> _value(String id, String path) => {
  'id': id,
  'component': 'Value',
  'value': {'path': path},
};

Map<String, Object?> _list(String id, String node, String row) => {
  'id': id,
  'component': 'Column',
  'children': {'path': '/$node/~children', 'componentId': row},
};

String _page(List<Map<String, Object?>> parts) =>
    pageDoc(parts).map(jsonEncode).join('\n');

/// A kept project: a key, a list of tanks, a page with a parameter, and an
/// HTML page that declares everything.
final _kept = DraftProject(
  id: 'p',
  manifest: 'project.json',
  labels: const DraftLabels(title: 'P'),
  docs: {
    'project.json': jsonEncode({
      'wyrm_views': 1,
      'id': 'p',
      'title': 'P',
      'home': 'main',
      'pages': [
        {'id': 'main', 'title': 'M', 'doc': 'main.a2ui.jsonl'},
        {
          'id': 'unit',
          'title': 'U',
          'doc': 'unit.a2ui.jsonl',
          'params': {
            'unit': {'under': '$_t/units'},
          },
        },
        {
          'id': 'html',
          'title': 'H',
          'kind': 'html',
          'file': 'a.html',
          'reads': ['wy/plant/**'],
        },
      ],
    }),
    'main.a2ui.jsonl': _page([
      {
        'id': 'root',
        'component': 'Column',
        'children': ['v', 'l'],
      },
      _value('v', '/$_t/temp'),
      _list('l', '$_t/tanks', 'row'),
      _value('row', 'level'),
    ]),
    'unit.a2ui.jsonl': _page([_value('root', '{unit}/speed')]),
    'a.html': '<p>',
  }.lock,
);

PictureReads _shown(List<Map<String, Object?>> parts, {DraftProject? now}) =>
    KeptReads.of(now ?? _kept).shown(bindingsOf(parseViewDoc(_page(parts))));

void main() {
  test('a key of a kept page is read; one the draft adds is not, and its '
      'part is marked', () {
    Set<String> keys(String key) =>
        _shown([_value('root', '/$key')]).bindings.keys;
    for (final key in [
      '$_t/temp',
      '$_t/tanks/t1/level', // a row of the kept list
      '$_t/units/u1/speed', // the page with its parameter
    ]) {
      expect(keys(key), {key});
      expect(_shown([_value('root', '/$key')]).withheld, isEmpty);
    }
    for (final key in [
      '$_t/secret', // only the HTML page declares it
      '$_t/temp/below',
      '$_t/tanks/t1/pressure',
      '$_t/tanks/*/level',
      '$_t/tanks/**',
      '$_t/units/u1/~act/speed',
      '$_t/units/u1?x/speed',
      '$_t/units/~meta/speed',
    ]) {
      expect(keys(key), isEmpty, reason: key);
      expect(_shown([_value('root', '/$key')]).withheld, {'root'});
    }
  });

  test('of a new project nothing is read', () {
    final kept = KeptReads.of(null).shown(
      bindingsOf(parseViewDoc(_page([_value('root', '/$_t/temp')]))),
    );
    expect(kept.bindings.read, isEmpty);
    expect(kept.withheld, {'root'});
  });

  test('a list the kept page has, with the paths of its rows and no other; '
      'of another list one row stands for all', () {
    final same = _shown([
      _list('root', '$_t/tanks', 'row'),
      {
        'id': 'row',
        'component': 'Column',
        'children': ['a', 'b'],
      },
      _value('a', 'level'),
      _value('b', 'pressure'),
    ]);
    expect(same.bindings.templates.single.rel, {'level'});
    expect(same.withheld, {'b'});
    expect(same.examples, isEmpty);

    final other = _shown([
      _list('root', '$_t/units', 'row'),
      _value('row', 'speed'),
    ]);
    expect(other.bindings.read, isEmpty);
    expect(other.withheld, {'root', 'row'});
    expect(other.examples, hasLength(1));
  });

  test('a condition on another key is one too', () {
    final r = _shown([
      {
        ..._value('root', '/$_t/temp'),
        'showWhen': {'path': '/$_t/secret', 'above': 5},
      },
    ]);
    expect(r.bindings.keys, {'$_t/temp'});
    expect(r.withheld, {'root'});
  });
}
