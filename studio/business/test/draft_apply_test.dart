// What a draft makes of a project (ADR 0058, amendment 2): the texts, the
// bases, the permissions a draft may never give, and what Undo gets back.
import 'dart:convert';

import 'package:business/wyrm/decode/draft.dart';
import 'package:business/wyrm/decode/draft_texts.dart';
import 'package:business/wyrm/decode/view_project.dart';
import 'package:business/wyrm/drafts/apply_draft.dart';
import 'package:business/wyrm/drafts/check_draft.dart';
import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:models/draft.dart';
import 'package:models/draft_change.dart';
import 'package:models/draft_labels.dart';
import 'package:models/grant.dart';
import 'package:models/json_value.dart';
import 'package:wyrm_client/wyrm_client.dart' show Perm;

String page(List<Map<String, Object?>> parts) =>
    '${jsonEncode({
      'version': 'v0.9.1',
      'createSurface': {'surfaceId': 's', 'catalogId': 'wyrm:views/0.1'},
    })}\n'
    '${jsonEncode({
      'version': 'v0.9.1',
      'updateComponents': {'surfaceId': 's', 'components': parts},
    })}\n';

String text(String t) => page([
  {'id': 'root', 'component': 'Text', 'text': t},
]);

String frame({
  String? allow,
  String file = 'plan.html',
  List<String>? writes,
}) => page([
  {
    'id': 'root',
    'component': 'Column',
    'children': ['f'],
  },
  {
    'id': 'f',
    'component': 'Artifact',
    'file': file,
    'writes': writes ?? ['wy/p/downstream/a/**'],
    'allowWrites': ?allow,
  },
]);

const _labels = DraftLabels(title: 'Boilers', description: 'd', style: 's');

DraftProject project({String? main, Map<String, String> more = const {}}) =>
    DraftProject(
      id: 'boilers',
      manifest: 'boilers.project.json',
      labels: _labels,
      docs: {
        'boilers.project.json': jsonEncode({
          'wyrm_views': 1,
          'id': 'boilers',
          'title': 'Boilers',
          'home': 'main',
          'kiosk': {'every_s': 9},
          'pages': [
            {
              'id': 'main',
              'title': 'Main',
              'doc': 'overview.a2ui.jsonl',
              'params': {
                'device': {'under': 'wy/p/downstream/a'},
              },
            },
          ],
          'nav': [
            {'page': 'main'},
          ],
        }),
        'overview.a2ui.jsonl': main ?? text('one'),
        ...more,
      }.lock,
    );

Draft draft(List<DraftChange> changes) =>
    Draft(title: 't', project: 'boilers', changes: changes.lock);

DraftMade made(Draft d, DraftProject? now) => applyDraft(d, now) as DraftMade;

List<String> broken(Draft d, DraftProject? now) => [
  for (final f in (applyDraft(d, now) as DraftBroken).faults) f.text,
];

const _artifact = DraftChange.artifact(
  file: 'plan.html',
  title: 'Plan',
  html: '<p>plan</p>',
  reads: IListConst(['wy/p/downstream/a/**']),
);

void main() {
  test('a page is replaced where it is, the rest stays as it was', () {
    final now = project();
    final m = made(
      draft([DraftChange.page(page: 'main', title: 'Main', doc: text('two'))]),
      now,
    );
    expect(m.next.docs['overview.a2ui.jsonl'], text('two'));
    expect(m.next.docs[now.manifest], now.docs[now.manifest]);
    expect(m.applied.after.keys, ['overview.a2ui.jsonl']);
    expect(m.next.labels, _labels);
    expect(undoDraft(m.applied, m.next)!.docs, now.docs);
  });

  test('a new page gets a file, a place and an item of the menu', () {
    final now = project();
    final m = made(
      draft([DraftChange.page(page: 'pumps', title: 'Pumps', doc: text('p'))]),
      now,
    );
    final p = viewProjectOf(m.next.docs[now.manifest]!);
    expect([for (final p in p.pages) p.id], ['main', 'pumps']);
    expect([for (final n in p.nav) n.page], ['main', 'pumps']);
    expect(p.everySeconds, 9);
    expect(p.page('main')!.params, {'device': 'wy/p/downstream/a'});
    expect(undoDraft(m.applied, m.next)!.docs, now.docs);
  });

  test('a menu that is given is the menu, with no item added to it', () {
    final nav = JsonValue.of([
      {
        'label': 'All',
        'children': [
          {'page': 'pumps'},
        ],
      },
    ]) as JsonList;
    final m = made(
      draft([
        DraftChange.page(page: 'pumps', title: 'Pumps', doc: text('p')),
        DraftChange.project(home: 'pumps', nav: nav),
      ]),
      project(),
    );
    final p = viewProjectOf(m.next.docs[m.next.manifest]!);
    expect(p.home, 'pumps');
    expect(p.nav.single.label, 'All');
    expect(p.nav.single.children.single.page, 'pumps');
  });

  test('a menu and a first page name pages that are there', () {
    final nav = JsonValue.of([
      {'page': 'gone'},
    ]) as JsonList;
    expect(
      broken(draft([DraftChange.project(home: 'none', nav: nav)]), project()),
      [
        'The menu names the page `gone`, which is not there.',
        'The first page `none` is not there.',
      ],
    );
  });

  test('a new project needs its settings and an id an address takes', () {
    final p = DraftChange.page(page: 'main', title: 'Main', doc: text('a'));
    expect(broken(draft([p]), null).single, contains('no project `boilers`'));
    for (final id in ['api', 'Boilers', 'a.b']) {
      expect(
        broken(
          Draft(
            title: 't',
            project: id,
            changes: [p, const DraftChange.project(title: 'B')].lock,
          ),
          null,
        ).single,
        contains('cannot name'),
      );
    }
    final m = made(
      draft([
        p,
        const DraftChange.project(title: 'B', tags: IListConst([' x', 'x'])),
      ]),
      null,
    );
    expect(m.next.labels, DraftLabels(title: 'B', tags: ['x'].lock));
    expect(viewProjectOf(m.next.docs['boilers.project.json']!).title, 'B');
    expect(stillAsMade(m.applied, m.next), isTrue);
    expect(undoDraft(m.applied, m.next), isNull);
  });

  test('a base that is not what is there is stale', () {
    final now = project();
    final hash = documentHash(text('one'));
    DraftChange main(String? base) => DraftChange.page(
      page: 'main',
      title: 'Main',
      doc: text('two'),
      base: base,
    );
    expect(staleChangesOf(draft([main(hash)]), now), isEmpty);
    expect(staleChangesOf(draft([main('0' * 64)]), now), {0});
    // new to its author, there by now
    expect(staleChangesOf(draft([main(null)]), now), {0});
    // read by its author, gone by now
    expect(staleChangesOf(draft([main(hash)]), null), {0});
    expect(
      staleChangesOf(
        draft([
          main(hash),
          DraftChange.project(
            title: 'x',
            base: documentHash(now.docs[now.manifest]!),
          ),
          _artifact,
        ]),
        now,
      ),
      isEmpty,
    );
  });

  group('allowWrites', () {
    test('is refused in a page that asks for it, wherever it hides', () {
      expect(
        broken(
          draft([
            DraftChange.page(
              page: 'x',
              title: 'X',
              doc: frame(allow: 'h'),
            ),
          ]),
          project(),
        ).single,
        contains('allowWrites'),
      );
      final hidden = page([
        {
          'id': 'root',
          'component': 'Text',
          'text': 'a',
          'more': [
            {'allowWrites': 'h'},
          ],
        },
      ]);
      expect(
        broken(
          draft([DraftChange.page(page: 'x', title: 'X', doc: hidden)]),
          project(),
        ),
        hasLength(1),
      );
    });

    test('a permission the person gave stays with the same part and file', () {
      final now = project(main: frame(allow: 'h'));
      for (final doc in [frame(), frame(allow: 'h')]) {
        final m = made(
          draft([DraftChange.page(page: 'main', title: 'Main', doc: doc)]),
          now,
        );
        expect(m.next.page('main'), contains('"allowWrites":"h"'));
      }
    });

    test('it is gone with another file, other keys or other bytes', () {
      final now = project(main: frame(allow: 'h'));
      for (final changes in [
        [
          DraftChange.page(
            page: 'main',
            title: 'Main',
            doc: frame(file: 'other.html'),
          ),
        ],
        [
          DraftChange.page(
            page: 'main',
            title: 'Main',
            doc: frame(writes: ['wy/**']),
          ),
        ],
        [
          DraftChange.page(page: 'main', title: 'Main', doc: frame()),
          _artifact,
        ],
        // the page is not in the draft, the file it places is
        [_artifact],
      ]) {
        final m = made(draft(changes), now);
        expect(m.next.page('main'), isNot(contains('allowWrites')));
      }
    });

    test('a permission taken away since is not given back by the draft', () {
      expect(
        broken(
          draft([
            DraftChange.page(
              page: 'main',
              title: 'Main',
              doc: frame(allow: 'h'),
            ),
          ]),
          project(main: frame()),
        ),
        hasLength(1),
      );
    });
  });

  test('an HTML file nothing places gets a page, with its writes off', () {
    final m = made(draft([_artifact]), project());
    final page = ManifestEdit.of(m.next.docs[m.next.manifest]!)!.pages.last;
    expect((page.id, page.file, page.html), ('plan', 'plan.html', true));
    expect(m.next.docs[m.next.manifest], isNot(contains('allowWrites')));
    // again: the same page, no second one
    final again = made(draft([_artifact]), m.next);
    expect(again.changesNothing, isTrue);
  });

  test('a file a part of the draft places gets no page of its own', () {
    final m = made(
      draft([
        DraftChange.page(
          page: 'x',
          title: 'X',
          doc: frame(writes: []),
        ),
        _artifact,
      ]),
      project(),
    );
    expect(
      ManifestEdit.of(m.next.docs[m.next.manifest]!)!.pages.map((p) => p.id),
      ['main', 'x'],
    );
    expect(m.next.page('x'), contains('"reads":["wy/p/downstream/a/**"]'));
  });

  test('undo leaves a project somebody changed alone', () {
    final now = project();
    final m = made(
      draft([
        DraftChange.page(page: 'main', title: 'Main', doc: text('two')),
        const DraftChange.project(title: 'New name', style: ''),
      ]),
      now,
    );
    expect(m.next.labels.style, isNull);
    DraftProject after({IMap<String, String>? docs, DraftLabels? labels}) =>
        DraftProject(
          id: now.id,
          manifest: now.manifest,
          docs: docs ?? m.next.docs,
          labels: labels ?? m.next.labels,
        );
    final back = undoDraft(m.applied, m.next)!;
    expect((back.docs, back.labels), (now.docs, now.labels));
    expect(
      undoDraft(
        m.applied,
        after(docs: m.next.docs.add('overview.a2ui.jsonl', text('three'))),
      ),
      isNull,
    );
    expect(
      undoDraft(m.applied, after(labels: const DraftLabels(title: 'Other'))),
      isNull,
    );
    // the builder's own Undo took the texts back: the labels follow
    expect(undoDraft(m.applied, after(docs: now.docs))!.labels, now.labels);
    // another page changed since: it stays
    final other = m.next.docs.add('other.a2ui.jsonl', text('o'));
    expect(
      undoDraft(m.applied, after(docs: other))!.docs['other.a2ui.jsonl'],
      text('o'),
    );
  });

  test('the checks name what an HTML file may not be or do', () {
    final d = draft([
      const DraftChange.artifact(
        file: 'a.html',
        title: 'A',
        html: '<iframe></iframe><script>new RTCPeerConnection()</script>',
        reads: IListConst(['temp', 'wy/q/**']),
        writes: IListConst(['wy/p/downstream/a/x']),
      ),
    ]);
    final m = made(d, project());
    final faults = draftFaultsOf(
      d,
      m.next,
      catalog: const {},
      tree: const {},
      grants: const [Grant(key: 'wy/p/**', level: Perm.write)],
    );
    expect(
      [for (final f in faults) '${f.level.name} ${f.text}'],
      [
        'bad `a.html` names `RTCPeerConnection`: it is not drawn.',
        'bad `a.html` holds a frame: it is not drawn.',
        'bad `temp` is no key: it does not start with `wy/`.',
        'warn You may not read all of `wy/q/**`.',
      ],
    );
    final reach = DraftReach.of(d, project(), m.next);
    expect(reach.writes, {'wy/p/downstream/a/x'});
  });
}
