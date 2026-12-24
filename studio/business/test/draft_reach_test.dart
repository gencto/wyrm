// What Accept allows is what the person is shown (ADR 0058, amendment 2):
// one function reads the reach of a project from every place that gives
// one, and the same checks run on each.
import 'dart:convert';

import 'package:business/wyrm/artifacts/artifact_page.dart';
import 'package:business/wyrm/decode/draft_texts.dart';
import 'package:business/wyrm/decode/draft_uses.dart';
import 'package:business/wyrm/drafts/apply_draft.dart';
import 'package:business/wyrm/drafts/check_draft.dart';
import 'package:business/wyrm/drafts/draft_reach.dart';
import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:models/draft.dart';
import 'package:models/draft_change.dart';
import 'package:models/draft_labels.dart';
import 'package:models/draft_use.dart';
import 'package:models/draft_use_kind.dart';
import 'package:models/grant.dart';
import 'package:models/json_value.dart';
import 'package:models/view_key_state.dart';
import 'package:wyrm_client/wyrm_client.dart' show Perm, Status, StatusCode;

const root = 'wy/p';
const html = '<p>plan</p>';

String page(List<Map<String, Object?>> parts) =>
    '${jsonEncode({
      'version': 'v0.9.1',
      'createSurface': {'surfaceId': 's', 'catalogId': 'wyrm:views/0.1'},
    })}\n'
    '${jsonEncode({
      'version': 'v0.9.1',
      'updateComponents': {'surfaceId': 's', 'components': parts},
    })}\n';

/// A page with the part [part] below its root.
String holds(Map<String, Object?> part) => page([
  {
    'id': 'root',
    'component': 'Column',
    'children': ['f'],
  },
  {'id': 'f', ...part},
]);

String artifact(Map<String, Object?> declared) =>
    holds({'component': 'Artifact', 'file': 'plan.html', ...declared});

/// Two pages, `main` with the parameter `device`, and the file plan.html.
DraftProject project({
  String? main,
  String? other,
  Map<String, Object?>? htmlPage,
}) => DraftProject(
  id: 'x',
  manifest: 'x.project.json',
  labels: const DraftLabels(title: 'X'),
  docs: {
    'x.project.json': jsonEncode({
      'wyrm_views': 1,
      'id': 'x',
      'title': 'X',
      'pages': [
        {
          'id': 'main',
          'title': 'Main',
          'doc': 'main.a2ui.jsonl',
          'params': {
            'device': {'under': 'wy/p/downstream/m'},
          },
        },
        {'id': 'other', 'title': 'Other', 'doc': 'other.a2ui.jsonl'},
        ?htmlPage,
      ],
      'nav': [
        {'page': 'main'},
      ],
    }),
    'main.a2ui.jsonl': main ?? page([_text]),
    'other.a2ui.jsonl': other ?? page([_text]),
    'plan.html': html,
  }.lock,
);

const _text = {'id': 'root', 'component': 'Text', 'text': 'a'};

Draft draft(List<DraftChange> changes) =>
    Draft(title: 't', project: 'x', changes: changes.lock);

DraftChange pageOf(String id, String doc) =>
    DraftChange.page(page: id, title: id, doc: doc);

DraftProject madeOf(Draft d, DraftProject now) =>
    (applyDraft(d, now) as DraftMade).next;

Set<DraftUse> newUses(Draft d, DraftProject now) =>
    DraftReach.ofProject(now, madeOf(d, now)).uses.toSet();

List<String> faults(
  Draft d,
  DraftProject now, {
  Map<String, ViewKeyState> tree = const {},
  List<Grant> grants = const [Grant(key: 'wy/p/**', level: Perm.write)],
  String? site = root,
}) => [
  for (final f in draftFaultsOf(
    d,
    now,
    madeOf(d, now),
    catalog: const {},
    tree: tree,
    grants: grants,
    root: site,
  ))
    // no catalog here: the parts are known to the test of `checkView`
    if (!f.text.contains('is not in the catalog')) '${f.level.name} ${f.text}',
];

DraftUse reads(String key, String place, [String? file]) =>
    DraftUse(kind: .read, key: key, place: place, file: file);

void main() {
  group('the page is read as it is drawn', () {
    String line(String kind, Map<String, Object?> body) =>
        '${jsonEncode({'version': 'v0.9.1', kind: body})}\n';
    String image(String surface, String src) => line('updateComponents', {
      'surfaceId': surface,
      'components': [
        {'id': 'root', 'component': 'Image', 'src': src},
      ],
    });
    final create = line('createSurface', {
      'surfaceId': 's',
      'catalogId': 'wyrm:views/0.1',
    });
    const drawn = 'http://drawn/a';
    const decoy = 'http://decoy/a';
    Set<String> loads(String doc) => {
      for (final u in newUses(draft([pageOf('other', doc)]), project()))
        if (u.kind == DraftUseKind.load) u.key,
    };
    Iterable<String> bad(String doc) => faults(
      draft([pageOf('other', doc)]),
      project(),
    ).where((f) => f.startsWith('bad'));

    test('a message for another surface is a fault and hides nothing', () {
      for (final doc in [
        create + image('s', drawn) + image('x', decoy),
        create + image('x', decoy) + image('s', drawn),
        image('x', decoy) + image('s', drawn) + create,
        image('s', drawn) + image('x', decoy) + create,
      ]) {
        expect(loads(doc), {drawn}, reason: doc);
        expect(bad(doc).join('\n'), contains('surface `x`'), reason: doc);
      }
      for (final more in [
        line('deleteSurface', {'surfaceId': 'x'}),
        line('updateDataModel', {'surfaceId': 'x', 'path': '/a', 'value': 1}),
        line('updateComponents', {'components': <Object>[]}),
        line('createSurface', {'surfaceId': 'x', 'catalogId': 'c'}),
        '${jsonEncode({
          'version': 'v0.9.1',
          'deleteSurface': {'surfaceId': 's'},
          'updateComponents': {'surfaceId': 's', 'components': <Object>[]},
        })}\n',
      ]) {
        final doc = create + image('s', drawn) + more;
        expect(loads(doc), {drawn}, reason: more);
        expect(
          bad(doc).where((f) => f.contains('Line 3')),
          isNotEmpty,
          reason: more,
        );
      }
    });

    test('a component sent twice is the last one; its line counts', () {
      final doc = create + image('s', decoy) + image('s', drawn);
      expect(loads(doc), {drawn});
      expect(bad(doc).where((f) => f.contains('Line')), isEmpty);
      final before = create + image('s', drawn);
      final diff = PartsDiff.of(before, doc);
      expect(diff.changed, isEmpty);
      expect(diff.rest, isFalse);
      final more = before.replaceFirst('"components"', '"x":1,"components"');
      expect(PartsDiff.of(before, more).rest, isTrue);
    });
  });

  test('the values and lists a page binds', () {
    final d = draft([
      pageOf(
        'other',
        holds({
          'component': 'Column',
          'value': {'path': '/wy/p/downstream/m/t'},
          'children': {
            'path': '/wy/p/downstream/m/~children',
            'componentId': 'row',
          },
        }),
      ),
    ]);
    expect(newUses(d, project()), {
      reads('wy/p/downstream/m/t', 'other'),
      reads('wy/p/downstream/m/*', 'other'),
    });
  });

  test('a draft with more keys than Studio looks up is refused: none is left '
      'unchecked behind the others', () {
    String reading(int n) => page([
      {
        'id': 'root',
        'component': 'Column',
        'children': [for (var i = 0; i < n; i++) 't$i'],
      },
      for (var i = 0; i < n; i++)
        {
          'id': 't$i',
          'component': 'Text',
          'text': {'path': '/wy/p/downstream/m/k$i'},
        },
    ]);
    Iterable<String> said(int n) => faults(
      draft([pageOf('other', reading(n))]),
      project(),
    ).where((f) => f.contains('keys'));
    expect(said(maxDraftKeys), isEmpty);
    expect(
      said(maxDraftKeys + 1).single,
      'bad The draft reads ${maxDraftKeys + 1} keys; Studio looks up at most '
      '$maxDraftKeys of one draft. Send fewer pages at a time.',
    );
  });

  test('an action is named apart from a write', () {
    String button(Map<String, Object?> context, String name) => holds({
      'component': 'Button',
      'action': {
        'event': {'name': name, 'context': context},
      },
    });
    Draft of(String doc) => draft([pageOf('other', doc)]);
    expect(
      newUses(
        of(button({'key': 'wy/p/storage/a', 'value': 1}, 'wyrm.set')),
        project(),
      ),
      {const DraftUse(kind: .set, key: 'wy/p/storage/a', place: 'other')},
    );
    expect(
      newUses(
        of(button({'key': 'wy/p/sys', 'action': 'grant'}, 'wyrm.invoke')),
        project(),
      ),
      {
        const DraftUse(
          kind: .act,
          key: 'wy/p/sys',
          action: 'grant',
          place: 'other',
        ),
      },
    );
    // an action that a value would name cannot be shown
    expect(
      faults(
        of(
          button({
            'key': 'wy/p/sys',
            'action': {'path': '/wy/p/storage/a'},
          }, 'wyrm.invoke'),
        ),
        project(),
      ),
      contains('bad The action it runs is not written out.'),
    );
  });

  test('a part Artifact that a page brings', () {
    final d = draft([
      pageOf(
        'other',
        artifact({
          'reads': ['wy/p/storage/**'],
          'writes': ['wy/p/storage/a', 'wy/p/sys/~act/grant'],
          'queries': ['dql:late'],
        }),
      ),
    ]);
    expect(newUses(d, project()), {
      reads('wy/p/storage/**', 'other', 'plan.html'),
      const DraftUse(
        kind: .query,
        key: 'dql:late',
        place: 'other',
        file: 'plan.html',
      ),
      // a pattern of `writes` sets and runs every action
      const DraftUse(
        kind: .command,
        key: 'wy/p/storage/a',
        place: 'other',
        file: 'plan.html',
        off: true,
      ),
      const DraftUse(
        kind: .act,
        key: 'wy/p/sys',
        action: 'grant',
        place: 'other',
        file: 'plan.html',
        off: true,
      ),
    });
    expect(
      faults(d, project(), grants: const []),
      containsAll([
        'warn You may not read all of `wy/p/storage/**`.',
        'warn You may not write all of `wy/p/storage/a`.',
      ]),
    );
  });

  test('a page parameter stands for everything below its node', () {
    final d = draft([
      pageOf(
        'main',
        artifact({
          'reads': ['{device}/temp'],
        }),
      ),
    ]);
    expect(newUses(d, project()), {
      reads('wy/p/downstream/m/**/temp', 'main', 'plan.html'),
    });
    expect(
      faults(d, project(), grants: const []),
      contains('warn You may not read all of `wy/p/downstream/m/**/temp`.'),
    );
    // a page without that parameter fills nothing: a fault, not silence
    final other = draft([
      pageOf(
        'other',
        artifact({
          'reads': ['{device}/temp'],
        }),
      ),
    ]);
    expect(faults(other, project()).first, startsWith('bad `{device}/temp`'));
    final bound = draft([
      pageOf(
        'other',
        page([
          {
            'id': 'root',
            'component': 'Value',
            'value': {'path': '/{device}/t'},
          },
        ]),
      ),
    ]);
    expect(
      faults(bound, project()),
      contains('bad `{device}` in `{device}/t` is no parameter of the page.'),
    );
  });

  test('a page that is an HTML file, and a wider declaration of it', () {
    DraftProject now(List<String> reads) => project(
      htmlPage: {
        'id': 'plan',
        'title': 'Plan',
        'kind': 'html',
        'file': 'plan.html',
        'reads': reads,
      },
    );
    Draft d(String html, List<String> reads) => draft([
      DraftChange.artifact(
        file: 'plan.html',
        title: 'Plan',
        html: html,
        reads: reads.lock,
      ),
    ]);
    const a = 'wy/p/storage/a';
    const all = 'wy/p/**';
    // the same bytes: only what is new; other bytes: all they may do
    expect(newUses(d(html, [a, all]), now([a])), {
      reads(all, 'plan', 'plan.html'),
    });
    expect(newUses(d('<p>new</p>', [a, all]), now([a])), {
      reads(a, 'plan', 'plan.html'),
      reads(all, 'plan', 'plan.html'),
    });
    expect(
      faults(d(html, [a, 'wy/q/**']), now([a])),
      contains('warn You may not read all of `wy/q/**`.'),
    );
    expect(
      faults(d('<iframe></iframe>', [a]), now([a])),
      contains(
        'bad `plan.html` holds a frame or a `link` element, or declares a '
        'shadow tree: it is not drawn.',
      ),
    );
  });

  test('a file replaced shows its reach on a page the draft leaves alone', () {
    final now = project(
      main: artifact({
        'reads': ['wy/p/storage/a'],
      }),
    );
    final d = draft([
      const DraftChange.artifact(
        file: 'plan.html',
        title: 'Plan',
        html: '<p>new</p>',
        reads: IListConst(['wy/q/x']),
      ),
    ]);
    expect(newUses(d, now), {reads('wy/q/x', 'main', 'plan.html')});
    expect(
      faults(d, now),
      contains('warn You may not read all of `wy/q/x`.'),
    );
  });

  test('a file or a declaration replaced takes the permission away', () {
    const writes = ['wy/p/storage/a'];
    final now = project(
      htmlPage: {
        'id': 'plan',
        'title': 'Plan',
        'kind': 'html',
        'file': 'plan.html',
        'writes': writes,
        'allowWrites': artifactHash(html),
      },
    );
    expect(now.docs[now.manifest], contains('allowWrites'));
    for (final (bytes, keys) in [
      ('$html<p>', writes),
      (html, ['wy/p/storage/**']),
    ]) {
      final next = madeOf(
        draft([
          DraftChange.artifact(
            file: 'plan.html',
            title: 'Plan',
            html: bytes,
            reads: const IListConst([]),
            writes: keys.lock,
          ),
        ]),
        now,
      );
      expect(next.docs[now.manifest], isNot(contains('allowWrites')));
      expect(
        projectUsesOf(next).where((u) => u.kind == DraftUseKind.command),
        everyElement(isA<DraftUse>().having((u) => u.off, 'off', isTrue)),
      );
    }
  });

  test('a part moved to another page is new there, its writes off', () {
    final declared = {
      'reads': ['wy/p/storage/a'],
      'writes': ['wy/p/storage/a'],
    };
    final now = project(
      main: artifact({...declared, 'allowWrites': artifactHash(html)}),
    );
    final d = draft([
      pageOf('main', page([_text])),
      pageOf('other', artifact(declared)),
    ]);
    expect(newUses(d, now), {
      reads('wy/p/storage/a', 'other', 'plan.html'),
      const DraftUse(
        kind: .command,
        key: 'wy/p/storage/a',
        place: 'other',
        file: 'plan.html',
        off: true,
      ),
    });
  });

  test('a query is the key of a stored query the person may read', () {
    Draft d(String query) => draft([
      pageOf(
        'other',
        artifact({
          'queries': [query],
        }),
      ),
    ]);
    const key = 'wy/p/downstream/dql/late';
    final now = project();
    expect(draftKeysOf(now, madeOf(d('dql:late'), now), root), {key});
    expect(
      faults(d('wy/p/sys/**'), now),
      contains('bad `wy/p/sys/**` is not `dql:<name>`.'),
    );
    expect(
      faults(
        d('dql:late'),
        now,
        tree: {key: ViewKeyState.refused(StatusCode.of(Status.notFound))},
      ),
      contains(
        'bad `dql:late` is not a stored query: `$key` does not exist.',
      ),
    );
    expect(
      faults(
        d('dql:late'),
        now,
        tree: {key: const ViewKeyState.ok()},
        grants: const [],
      ),
      contains('warn You may not read the stored query `dql:late`.'),
    );
    expect(
      faults(d('dql:late'), now, tree: {key: const ViewKeyState.ok()}),
      isNot(contains(contains('late'))),
    );
    expect(
      faults(d('dql:late'), now),
      contains(
        'warn `dql:late` was not found out about: `$key` did not answer.',
      ),
    );
    expect(
      faults(d('dql:late'), now, site: null),
      contains('warn `dql:late` was not looked up.'),
    );
  });

  test('a menu that lists the children of a node reads them', () {
    final d = draft([
      DraftChange.project(
        nav: JsonValue.of(const [
          {'page': 'main', 'each': 'device'},
        ]) as JsonList,
      ),
    ]);
    expect(newUses(d, project()), {
      const DraftUse(kind: .read, key: 'wy/p/downstream/m/*'),
    });
  });

  group('a flow', () {
    JsonMap def(
      Map<String, Object?> nodes, {
      Map<String, Object?> more = const {},
    }) => JsonValue.of({'nodes': nodes, ...more}) as JsonMap;

    test('its sources, targets and level', () {
      final now = def({
        'a': {'type': 'subscribe', 'key': 'downstream/m/t'},
      });
      final next = def(
        {
          'a': {'type': 'subscribe', 'key': 'wy/p/downstream/m/t'},
          'b': {'type': 'load_value', 'key_scope': 'storage/**'},
          'c': {'type': 'list_children', 'path': 'wy/q/sys/links'},
          'd': {'type': 'set', 'path': 'storage/x/'},
          'e': {
            'type': 'invoke',
            'path': 'wy/q/sys/links',
            'action': 'install',
          },
        },
        more: {
          'permissions': {'maxperm': 'config'},
        },
      );
      final reach = DraftReach.ofFlow(now, next, root);
      expect(reach.uses.toSet(), {
        reads('wy/p/storage/**', 'b'),
        reads('wy/q/sys/links', 'c'),
        reads('wy/q/sys/links/*', 'c'),
        const DraftUse(kind: .set, key: 'wy/p/storage/x', place: 'd'),
        const DraftUse(
          kind: .act,
          key: 'wy/q/sys/links',
          action: 'install',
          place: 'e',
        ),
      });
      expect((reach.maxpermWas, reach.maxperm), (null, 'config'));
      expect(reach.maxpermChanges, isTrue);
      const write = [Grant(key: 'wy/**', level: Perm.write)];
      expect(
        [
          for (final f in flowReachFaultsOf(0, next, root, write)) f.text,
        ],
        [
          'You may not read `wy/q/sys/links`.',
          'You may not read `wy/q/sys/links/*`.',
          'You may not run `install` of `wy/q/sys/links`.',
        ],
      );
    });

    test('inside custom blocks, their copies and a repeat', () {
      final next = def(
        {
          'all': {
            'type': 'block:pump',
            'each': {
              'items': ['p1', 'p2'],
            },
          },
          'rows': {'type': 'repeat', 'block': 'stop'},
        },
        more: {
          'blocks': {
            'pump': {
              'nodes': {
                'on': {'type': 'set', 'path': 'downstream/{item}/on'},
                'in': {'type': 'block:stop'},
              },
            },
            'stop': {
              'nodes': {
                'x': {'type': 'invoke', 'path': 'storage', 'action': 'clear'},
              },
            },
          },
        },
      );
      DraftUse clear(String place) => DraftUse(
        kind: .act,
        key: 'wy/p/storage',
        action: 'clear',
        place: place,
      );
      expect(DraftReach.ofFlow(null, next, root).uses.toSet(), {
        const DraftUse(
          kind: .set,
          key: 'wy/p/downstream/p1/on',
          place: 'all/0/on',
        ),
        const DraftUse(
          kind: .set,
          key: 'wy/p/downstream/p2/on',
          place: 'all/1/on',
        ),
        clear('all/0/in/x'),
        clear('all/1/in/x'),
        clear('rows/x'),
      });
    });

    group('that places a flow on a site below', () {
      Map<String, Object?> deploy(Object? def, {String on = 'wy/q'}) => {
        'type': 'invoke',
        'path': '$on/dataflows/',
        'action': 'deploy',
        'args': {'def': ?def},
      };
      const inner = {
        'id': 'night',
        'nodes': {
          't': {'type': 'subscribe', 'key': 'downstream/m/t'},
          'v': {'type': 'set', 'path': 'downstream/m/valve'},
          'r': {'type': 'invoke', 'path': 'storage', 'action': 'clear'},
        },
      };

      test('what the placed flow reads, sets and runs there is shown', () {
        final reach = DraftReach.ofFlow(
          null,
          def({'e': deploy(inner)}),
          root,
        );
        const there = 'wy/q/dataflows/night';
        expect(reach.uses.toSet(), {
          const DraftUse(
            kind: .act,
            key: 'wy/q/dataflows',
            action: 'deploy',
            place: 'e',
          ),
          const DraftUse(
            kind: .read,
            key: 'wy/q/downstream/m/t',
            place: 'e/t',
            placed: there,
          ),
          const DraftUse(
            kind: .set,
            key: 'wy/q/downstream/m/valve',
            place: 'e/v',
            placed: there,
          ),
          const DraftUse(
            kind: .act,
            key: 'wy/q/storage',
            action: 'clear',
            place: 'e/r',
            placed: there,
          ),
        });
      });

      test('a placed flow that changes is a new reach', () {
        Map<String, Object?> with_(String path) => {
          'id': 'night',
          'nodes': {
            'v': {'type': 'set', 'path': path},
          },
        };
        final reach = DraftReach.ofFlow(
          def({'e': deploy(with_('downstream/m/valve'))}),
          def({'e': deploy(with_('downstream/m/pump'))}),
          root,
        );
        expect([for (final u in reach.uses) u.key], ['wy/q/downstream/m/pump']);
      });

      test('a flow it places in turn is followed, to a bound', () {
        Map<String, Object?> nested(int levels) => {
          'id': 'f$levels',
          'nodes': {
            's': {'type': 'set', 'path': 'storage/x$levels'},
            if (levels > 0) 'd': deploy(nested(levels - 1), on: 'wy/r'),
          },
        };
        final two = flowUsesOf(def({'e': deploy(nested(1))}), root);
        expect(two.faults, isEmpty);
        expect(
          {
            for (final u in two.uses)
              if (u.kind == DraftUseKind.set) (u.key, u.place, u.placed),
          },
          {
            ('wy/q/storage/x1', 'e/s', 'wy/q/dataflows/f1'),
            ('wy/r/storage/x0', 'e/d/s', 'wy/r/dataflows/f0'),
          },
        );
        final deep = flowReachFaultsOf(
          0,
          def({'e': deploy(nested(maxPlacedFlows))}),
          root,
          const [Grant(key: 'wy/**', level: Perm.config)],
        );
        expect(
          [for (final f in deep) '${f.level.name} ${f.text}'],
          ['bad The flows it places on other sites nest too deep.'],
        );
      });

      test('a flow to place that is no constant map is a fault', () {
        final edges = {
          'edges': [
            ['a.out', 'wired.arg.def'],
          ],
        };
        final bad = def({
          'none': deploy(null),
          'text': deploy('{"nodes": {}}'),
          'wired': deploy(inner),
          'own': deploy(inner, on: 'wy/p'),
          'short': {
            'type': 'invoke',
            'path': 'dataflows',
            'action': 'deploy',
            'args': {'def': 7},
          },
        }, more: edges);
        expect(
          {
            for (final f in flowReachFaultsOf(0, bad, root, const []))
              if (f.level.name == 'bad') f.part: f.text,
          },
          {
            'none': 'The flow it places is not written out in the block.',
            'text': 'The flow it places is not written out in the block.',
            'wired':
                'The flow it places comes from a wire, so it is not known.',
            'short': 'The flow it places is not written out in the block.',
          },
        );
        // on its own site the engine takes no such block; its reach is
        // shown all the same
        expect(
          flowUsesOf(bad, root).uses.where((u) => u.place == 'own/v'),
          hasLength(1),
        );
      });

      test('the person needs write on what a placed flow commands', () {
        const grants = [
          Grant(key: 'wy/p/**', level: Perm.config),
          Grant(key: 'wy/q/dataflows/**', level: Perm.config),
          Grant(key: 'wy/q/downstream/**', level: Perm.write),
        ];
        expect(
          [
            for (final f in flowReachFaultsOf(
              0,
              def({'e': deploy(inner)}),
              root,
              grants,
            ))
              f.text,
          ],
          ['You may not run `clear` of `wy/q/storage`.'],
        );
      });
    });

    test('a field that gives a reach Studio does not know is a fault', () {
      final bad = def({
        'a': {'type': 'new_reader', 'node_scope': 'sys/**'},
        'b': {'type': 'invoke', 'path': 'storage'},
        'c': {'type': 'block:gone'},
      });
      final said = flowReachFaultsOf(0, bad, root, const []);
      expect(
        [for (final f in said) '${f.level.name} ${f.part}'],
        [
          'bad a',
          'bad b',
          'bad c',
        ],
      );
    });
  });
}
