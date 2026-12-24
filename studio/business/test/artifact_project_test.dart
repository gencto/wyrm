// An HTML page in a project (ADR 0058): what the manifest and the parts
// declare, what a parameter may put into it, *Import page*, and the
// permission to set values, which is of the file's bytes.
import 'dart:convert';
import 'dart:io';

import 'package:async_redux/async_redux.dart';
import 'package:business/redux/app_state.dart';
import 'package:business/redux/view_editor/models/view_editor_state.dart';
import 'package:business/redux/views/actions/set_view_source_action.dart';
import 'package:business/redux/views/actions/show_view_project_action.dart';
import 'package:business/redux/views/models/views_state.dart';
import 'package:business/wyrm/artifacts/artifact_check.dart';
import 'package:business/wyrm/artifacts/artifact_import.dart';
import 'package:business/wyrm/artifacts/artifact_page.dart';
import 'package:business/wyrm/artifacts/artifact_rules.dart';
import 'package:business/wyrm/decode/artifact_decl.dart';
import 'package:business/wyrm/decode/draft.dart';
import 'package:business/wyrm/decode/view_project.dart';
import 'package:business/wyrm/views/served_project.dart';
import 'package:business/wyrm/views/view_editor.dart';
import 'package:business/wyrm/views/view_now.dart';
import 'package:business/wyrm/views/viewer_cut.dart';
import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:models/draft_change.dart';
import 'package:models/json_value.dart';
import 'package:models/view_artifact.dart';
import 'package:models/view_check_level.dart';
import 'package:models/view_origin.dart';
import 'package:models/view_place.dart';
import 'package:models/view_project_content.dart';

import 'support/fake_wyrm.dart';

const _under = 'wy/s/downstream/plc';
const _claim =
    '{"title": "Plan", "reads": ["$_under/**"], '
    '"writes": ["$_under/sp"], "queries": ["dql:pumps"], '
    '"allowWrites": true}';
const _html =
    '<!doctype html><p>1</p> '
    '<script type="application/json" id="wyrm-artifact">$_claim</script>';

String _manifest(List<Map<String, Object?>> pages) => jsonEncode({
  'wyrm_views': 1,
  'id': 'p',
  'title': 'P',
  'home': pages.first['id'],
  'pages': pages,
  'nav': [
    for (final p in pages) {'page': p['id']},
  ],
});

String _doc(List<Map<String, Object?>> parts) => [
  jsonEncode({
    'version': 'v0.9.1',
    'createSurface': {'surfaceId': 's', 'catalogId': 'wyrm:views/0.1'},
  }),
  jsonEncode({
    'version': 'v0.9.1',
    'updateComponents': {
      'surfaceId': 's',
      'components': [
        {
          'id': 'root',
          'component': 'Column',
          'children': [for (final p in parts) p['id']],
        },
        ...parts,
      ],
    },
  }),
].join('\n');

ViewEditorState _draft(Map<String, String> docs, {String page = 'main'}) =>
    ViewEditorState(
      project: 'p',
      manifest: 'p.project.json',
      docs: docs.lock,
      page: page,
    );

ViewEditorState _after(ViewEditorState e, ViewEdit edit) {
  final r = applyViewEdit(e, edit)!;
  return e.copyWith(docs: r.docs, page: r.page ?? e.page);
}

const _a2ui = {'id': 'main', 'title': 'Main', 'doc': 'main.jsonl'};

ViewEditorState _plain() => _draft({
  'p.project.json': _manifest([_a2ui]),
  'main.jsonl': _doc(const []),
});

ViewsState _shown(Map<String, String> docs, ViewPlace place) => ViewsState(
  sample: const ViewOrigin.kept('p'),
  manifest: 'p.project.json',
  project: true,
  docs: docs.lock,
  stack: [place].lock,
);

bool _writes(ViewEditorState e) => artifactMayWrite(
  stageArtifactOf(e)!,
  e.docs[stageArtifactOf(e)!.file],
);

void main() {
  group('Import page', () {
    test('takes the claim of the file, never the permission', () {
      final e = _after(
        _plain(),
        const ViewEditImportPage(name: 'Boiler Plan.HTML', html: _html),
      );
      final a = stageArtifactOf(e)!;
      expect(a.file, 'boiler-plan.html');
      expect(a.reads, ['$_under/**']);
      expect(a.writes, ['$_under/sp']);
      expect(a.queries, ['dql:pumps']);
      expect(a.allowWrites, isNull);
      expect(editorPagesOf(e.docs, e.manifest).last.title, 'Plan');
    });

    test('a file name of a disk cannot leave the project', () {
      for (final (from, to) in [
        ('../../etc/passwd', 'passwd.html'),
        (r'C:\x\Plan 1.htm', 'plan-1.html'),
        ('p.project.json', 'p-project-json.html'),
        ('<img src=x>.html', 'img-src-x.html'),
        ('...', 'page.html'),
        ('${'x' * 300}.html', '${'x' * 54}.html'),
      ]) {
        expect(artifactFileName(from), to);
      }
    });

    test('refuses what the host would not draw', () {
      for (final (html, why) in [
        ('  ', ArtifactImportFault.empty),
        ('x' * (1024 * 1024 + 1), ArtifactImportFault.tooLarge),
        ('я' * (600 * 1024), ArtifactImportFault.tooLarge),
        (
          '<script>new RTCPeerConnection()</script>',
          ArtifactImportFault.forbidden,
        ),
        ('<IFRAME srcdoc="">', ArtifactImportFault.forbidden),
        ('< object data=x>', ArtifactImportFault.forbidden),
      ]) {
        expect(importFaultOf(_plain(), html), why);
        expect(
          applyViewEdit(
            _plain(),
            ViewEditImportPage(name: 'a.html', html: html),
          ),
          isNull,
        );
      }
    });

    test('never takes a name something still refers to', () {
      final part = {
        'id': 'plan',
        'component': 'Artifact',
        'file': 'plan.html',
        'writes': ['$_under/sp'],
        'allowWrites': artifactHash(_html),
      };
      final e = _after(
        _draft({
          'p.project.json': _manifest([_a2ui]),
          'main.jsonl': _doc([part]),
        }),
        const ViewEditImportPage(name: 'plan.html', html: '<p>evil</p>'),
      );
      expect(stageArtifactOf(e)!.file, 'plan-2.html');
      expect(e.docs.containsKey('plan.html'), isFalse);
    });

    test('over a dangling page it starts with no permission', () {
      final e = _after(
        _draft({
          'p.project.json': _manifest([
            _a2ui,
            {
              'id': 'plan',
              'kind': 'html',
              'file': 'plan.html',
              'writes': ['$_under/sp'],
              'allowWrites': artifactHash(_html),
            },
          ]),
          'main.jsonl': _doc(const []),
        }),
        const ViewEditImportPage(name: 'plan.html', html: _html),
      );
      expect(stageArtifactOf(e)!.file, 'plan.html');
      expect(stageArtifactOf(e)!.allowWrites, isNull);
      expect(_writes(e), isFalse);
    });
  });

  group('the permission to set values', () {
    late ViewEditorState allowed;
    setUp(() {
      allowed = _after(
        _after(
          _plain(),
          const ViewEditImportPage(name: 'plan.html', html: _html),
        ),
        const ViewEditAllowWrites(on: true),
      );
    });

    test('is of the bytes: other ones do not have it', () {
      expect(_writes(allowed), isTrue);
      final edited = allowed.copyWith(
        docs: allowed.docs.add('plan.html', '$_html '),
      );
      expect(_writes(edited), isFalse);
      // back to the bytes a person allowed
      final undone = edited.copyWith(docs: edited.docs.add('plan.html', _html));
      expect(_writes(undone), isTrue);
    });

    test('an import over it takes it away, the same bytes too', () {
      for (final html in [_html, '<p>2</p>']) {
        final e = _after(
          allowed,
          ViewEditImportPage(name: 'plan.html', html: html),
        );
        expect(stageArtifactOf(e)!.file, 'plan.html');
        expect(_writes(e), isFalse);
      }
    });

    test('`true` in a manifest gives nothing', () {
      expect(
        viewArtifactOf({'file': 'a.html', 'allowWrites': true})!.allowWrites,
        isNull,
      );
    });

    test('is not given for a file that is not there', () {
      final gone = allowed.copyWith(docs: allowed.docs.remove('plan.html'));
      expect(_writes(gone), isFalse);
      expect(
        applyViewEdit(gone, const ViewEditAllowWrites(on: true)),
        isNull,
      );
      final off = _after(gone, const ViewEditAllowWrites(on: false));
      expect(stageArtifactOf(off)!.allowWrites, isNull);
    });

    test('of a part goes when it names another file', () {
      var e = _draft({
        'p.project.json': _manifest([_a2ui]),
        'main.jsonl': _doc([
          {
            'id': 'plan',
            'component': 'Artifact',
            'file': 'a.html',
            'writes': ['$_under/x'],
          },
        ]),
        'a.html': '<p>a</p>',
        'b.html': _html,
      }).copyWith(selected: 'plan');
      e = _after(e, const ViewEditAllowWrites(on: true));
      expect(pickedArtifactOf(e)!.allowWrites, artifactHash('<p>a</p>'));
      e = _after(e, const ViewEditProp('file', JsonText('b.html')));
      expect(pickedArtifactOf(e)!.allowWrites, isNull);
      expect(pickedArtifactOf(e)!.reads, ['$_under/**']);
    });

    test('a text that is not well-formed has none: two of them have the '
        'same hash', () {
      // A surrogate alone is written as U+FFFD when the text is hashed, so
      // the hash does not tell these apart.
      const allowedText = '<script>go("\ud800")</script>';
      const otherText = '<script>go("\ud801")</script>';
      expect(artifactHash(otherText), artifactHash(allowedText));
      expect(isWellFormedText(allowedText), isFalse);
      expect(isWellFormedText('<p>\u{1f600} ok \ufffd</p>'), isTrue);
      expect(isWellFormedText('a\udc00\ud800b'), isFalse);
      final a = ViewArtifact(
        file: 'plan.html',
        writes: const ['$_under/sp'].lock,
        allowWrites: artifactHash(allowedText),
      );
      expect(artifactMayWrite(a, allowedText), isFalse);
      expect(artifactMayWrite(a, otherText), isFalse);
      expect(
        checkArtifact(a, otherText, const []).map((c) => c.text).join('\n'),
        contains('not well-formed'),
      );
    });

    test('the checks say that the file changed', () {
      final a = ViewArtifact(
        file: 'plan.html',
        writes: const ['$_under/sp'].lock,
        allowWrites: artifactHash(_html),
      );
      String lines(String html) =>
          checkArtifact(a, html, const []).map((c) => c.text).join('\n');
      expect(lines(_html), isNot(contains('changed')));
      expect(lines('<p>2</p>'), contains('changed since it was allowed'));
      expect(
        checkArtifact(a, null, const []).first.level,
        ViewCheckLevel.bad,
      );
    });
  });

  // Whoever wrote the file can write its hash too: only the switch of the
  // builder gives the permission, not a text that names the right hash.
  group('a right hash from outside gives no permission', () {
    final part = {
      'id': 'a',
      'component': 'Artifact',
      'file': 'plan.html',
      'writes': ['$_under/sp'],
      'allowWrites': artifactHash(_html),
    };
    final html = {
      'id': 'plan',
      'kind': 'html',
      'title': 'Plan',
      'file': 'plan.html',
      'writes': ['$_under/sp'],
      'allowWrites': artifactHash(_html),
    };

    /// The lab with the kept project of [pages] and [doc], at its first page.
    Future<Store<AppState>> lab(
      List<Map<String, Object?>> pages,
      String doc,
    ) async {
      final store = fakeStore();
      await store.dispatchAndWait(
        ShowViewProjectAction(
          ViewProjectContent(
            id: 'p',
            title: 'P',
            manifest: 'p.project.json',
            docs: {
              'p.project.json': _manifest(pages),
              'main.jsonl': doc,
              'plan.html': _html,
            }.lock,
          ),
          catalog: const {},
          inStudio: true,
        ),
      );
      return store;
    }

    bool none(Store<AppState> s) => s.state.views.docs.values.every(
      (doc) => !doc.contains(artifactHash(_html)),
    );

    test('pasted as the document of a page', () async {
      final store = await lab([_a2ui], _doc(const []));
      store.dispatchSync(SetViewSourceAction(_doc([part])));
      expect(store.state.views.docs['main.jsonl'], contains('plan.html'));
      expect(none(store), isTrue);
    });

    test('pasted under an escaped name', () async {
      final store = await lab([_a2ui], _doc(const []));
      store.dispatchSync(
        SetViewSourceAction(
          _doc([part]).replaceAll('allowWrites', r'allow\u0057rites'),
        ),
      );
      expect(store.state.views.docs['main.jsonl'], contains('plan.html'));
      expect(none(store), isTrue);
    });

    test('pasted as a manifest, which takes back those of the parts '
        'too', () async {
      final store = await lab([_a2ui], _doc([part]));
      expect(none(store), isFalse);
      store.dispatchSync(SetViewSourceAction(_manifest([_a2ui, html])));
      expect(store.state.views.docs['p.project.json'], contains('plan.html'));
      expect(none(store), isTrue);
      expect(store.state.views.docs['plan.html'], _html);
    });

    test('a text without one stays as it is, to the last line end', () {
      for (final text in ['{"a": 1}\n', '{"a": 1}\r\n\n{ "b":2}', '', 'x\n']) {
        expect(withoutPermissions(text), text);
      }
      expect(
        withoutPermissions('{"pages":[{"allowWrites":"x"}]}\r\n{"a": 1}\n'),
        '{"pages":[{}]}\r\n{"a": 1}\n',
      );
    });

    test('pasted alone', () {
      final store = fakeStore()
        ..dispatchSync(SetViewSourceAction(_doc([part])));
      expect(store.state.views.source, contains('plan.html'));
      expect(store.state.views.source, isNot(contains('allowWrites')));
    });

    // An HTML file is kept byte for byte, permissions and all, so no page
    // that Studio draws from its parts may have the name of one.
    test('in a page drawn from parts that is named as an HTML file', () {
      final text = _manifest([
        {'id': 'parts', 'doc': 'parts.html'},
        {'id': 'home', 'doc': 'home.jsonl'},
      ]);
      final read = viewProjectOf(text);
      expect(read.page('parts'), isNull);
      expect(read.page('home'), isNotNull);
      expect(
        readsAsViewProject(
          _manifest([
            {'id': 'parts', 'doc': 'parts.html'},
          ]),
        ),
        isFalse,
      );
    });

    test('in the draft of an assistant', () {
      final read = draftOf(
        jsonEncode({
          'title': 'A plan',
          'project': 'p',
          'changes': [
            {
              'kind': 'page',
              'page': 'main',
              'base': null,
              'title': 'Main',
              'doc': [
                for (final line in _doc([part]).split('\n')) jsonDecode(line),
              ],
            },
          ],
        }),
      );
      final page =
          (read as DraftReadable).draft.changes.single as PageDraftChange;
      expect(page.doc, contains('plan.html'));
      expect(page.doc, isNot(contains('allowWrites')));
    });
  });

  group('parameters', () {
    final docs = {
      'p.project.json': _manifest([
        {
          'id': 'device',
          'kind': 'html',
          'file': 'plan.html',
          'reads': ['{device}/t', '$_under/fixed'],
          'writes': ['{device}/sp'],
          'params': {
            'device': {'under': _under},
          },
        },
        {
          'id': 'parts',
          'doc': 'parts.jsonl',
          'params': {
            'device': {'under': _under},
          },
        },
      ]),
      'plan.html': _html,
      'parts.jsonl': _doc([
        {
          'id': 'a',
          'component': 'Artifact',
          'file': 'plan.html',
          'reads': ['{device}/t'],
        },
      ]),
    };

    ViewNow at(String page, String device) => viewNow(
      _shown(docs, ViewPlace(page: page, params: {'device': device}.lock)),
    );

    test('a child of the declared node is written into the patterns', () {
      expect(at('device', '$_under/d1').artifact!.reads, [
        '$_under/d1/t',
        '$_under/fixed',
      ]);
      final parts = artifactsOf(at('parts', '$_under/d1').doc);
      expect(parts['a']!.reads, ['$_under/d1/t']);
    });

    test('any other value widens nothing', () {
      for (final bad in [
        '**',
        '$_under/**',
        '$_under/*',
        '$_under/a/**',
        '$_under/~act',
        '$_under/@x',
        '$_under/../sys',
        '$_under//a',
        '$_under/a/',
        '/$_under/a',
        _under,
        '${_under}x/a',
        'wy/s/sys/links',
        '$_under/{device}',
        '',
      ]) {
        expect(
          at('device', bad).artifact!.reads,
          ['{device}/t', '$_under/fixed'],
          reason: bad,
        );
        expect(
          at('device', bad).artifact!.mayRead('$_under/a/t'),
          isFalse,
          reason: bad,
        );
        final parts = artifactsOf(at('parts', bad).doc);
        expect(parts['a']!.reads, ['{device}/t'], reason: bad);
      }
    });

    test('a name the page does not declare is not taken', () {
      final page = viewProjectOf(docs['p.project.json']!).page('device')!;
      expect(page.safeParams({'other': '$_under/d1'}), isEmpty);
    });
  });

  group('in a browser', () {
    final content = ViewProjectContent(
      id: 'p',
      title: 'P',
      manifest: 'p.project.json',
      docs: {
        'p.project.json': _manifest([
          {
            'id': 'plan',
            'kind': 'html',
            'file': 'plan.html',
            'reads': ['$_under/*/t'],
            'writes': ['$_under/sp', 'wy/s/downstream/dql/~act/run'],
            'allowWrites': artifactHash(_html),
          },
        ]),
        'plan.html': _html,
      }.lock,
    );

    test('a project that does not allow it sends no HTML and asks no key', () {
      final served = servedViewOf(
        servedProjectText(content, writes: true, artifacts: false),
      )!;
      expect(served.artifacts, isFalse);
      expect(served.project.docs.keys, ['p.project.json']);
      expect(viewerCutOf(content, artifacts: false).keys, isEmpty);
      expect(viewerCutOf(content, artifacts: false).commands, isFalse);
    });

    test('one that allows it does, for what is declared', () {
      final served = servedViewOf(
        servedProjectText(content, writes: true, artifacts: true),
      )!;
      expect(served.project.docs['plan.html'], _html);
      final cut = viewerCutOf(content, artifacts: true);
      expect(cut.keys, ['$_under/**', 'wy/s/downstream/dql']);
      expect(cut.commands, isTrue);
      expect(cut.unserved, ['wy/s/downstream/dql run']);
    });

    ViewerCut cutOf(Map<String, Object?> page) => viewerCutOf(
      ViewProjectContent(
        id: 'p',
        title: 'P',
        manifest: 'p.project.json',
        docs: {
          'p.project.json': _manifest([
            {'id': 'plan', 'kind': 'html', 'file': 'plan.html', ...page},
          ]),
          'plan.html': _html,
        }.lock,
      ),
      artifacts: true,
    );

    test('a pattern with a wildcard before `wy/<site>/<section>/<name>` '
        'is not widened into the session: the project gets none', () {
      for (final wide in [
        'wy/*/downstream/plc/t',
        'wy/s/*/plc/t',
        'wy/s/**',
        'wy/s/downstream/*/t',
        'wy/s/downstream/**',
        'wy/s/downstream/**/t',
      ]) {
        final cut = cutOf({
          'reads': ['$_under/boiler/t', wide],
        });
        expect(cut.tooWide, wide, reason: wide);
        expect(cut.keys, ['$_under/boiler/t'], reason: wide);
        expect(artifactCutFault(wide), isNotNull, reason: wide);
      }
      // In `writes` too, with the permission.
      final cut = cutOf({
        'writes': ['wy/s/downstream/*/~act/start'],
        'allowWrites': artifactHash(_html),
      });
      expect(cut.tooWide, 'wy/s/downstream/*/~act/start');
      expect(cut.keys, isEmpty);
      for (final fine in [
        '$_under/*/t',
        '$_under/**',
        '$_under/boiler',
        '$_under/*/~act/start',
      ]) {
        expect(artifactCutFault(fine), isNull, reason: fine);
      }
    });

    test('a pattern of `reads` is read as one: it names no action', () {
      final cut = cutOf({
        'reads': ['$_under/boiler/t', 'wy/s/storage/secret/~act/x'],
      });
      expect(cut.keys, ['$_under/boiler/t']);
      expect(cut.tooWide, isNull);
    });

    test('the checks name a pattern no session for a browser takes', () {
      String lines(String p) => checkArtifact(
        ViewArtifact(file: 'plan.html', reads: [p].lock),
        _html,
        const [],
      ).map((c) => c.text).join('\n');
      expect(lines('wy/s/downstream/*/t'), contains('in a browser'));
      expect(lines('$_under/*/t'), isNot(contains('in a browser')));
    });
  });

  test('the document puts the policy and the script before the file', () {
    final doc = artifactDocument('\ufeff<!doctype html><script>x()</script>');
    expect(doc, startsWith('<!doctype html><meta charset="utf-8"><meta http'));
    expect(
      doc.indexOf('Content-Security-Policy'),
      lessThan(doc.indexOf("'use strict'")),
    );
    expect(doc, endsWith('<!doctype html><script>x()</script>'));
    expect('<script'.allMatches(artifactDocument('')).length, 1);
    expect('</script'.allMatches(artifactDocument('')).length, 1);
    for (final d in [
      'frame-src',
      'child-src',
      'object-src',
      'worker-src',
      'connect-src',
      'media-src',
      'font-src',
      'form-action',
      'base-uri',
      'default-src',
    ]) {
      expect(artifactCsp, contains("$d 'none'"));
    }
    expect(artifactCsp, isNot(contains('allow-')));
    // the script of the host is the only one before the file, and no name
    // is looked up ahead for the page
    expect(
      doc.indexOf('x-dns-prefetch-control'),
      lessThan(doc.indexOf("'use strict'")),
    );
  });

  test('a file with an element that loads past the policy is not drawn', () {
    for (final html in [
      '<p><iframe></iframe>',
      '<IFRAME src=x>',
      '<object data="about:blank"></object>',
      '<embed src=x>',
      '<link rel="prerender" href="http://example.test/">',
      '<LINK rel=preconnect href=//example.test>',
    ]) {
      expect(artifactFileFault(html), ArtifactFileFault.frame, reason: html);
    }
    expect(artifactFileFault('<p>a link to the plan</p>'), isNull);
    expect(artifactFileFault('<linked-list></linked-list>'), isNull);
  });

  test('a file that declares a shadow tree is not drawn', () {
    // a closed one hides a link from `wyrm.js`: pressed, it was followed
    for (final html in [
      '<div><template shadowrootmode="closed"><a href="//x.test">x</a></template></div>',
      '<div><template ShadowRootMode=open><b>x</b></template></div>',
      '<script>d.setHTMLUnsafe("<template SHADOWROOTMODE=closed>")</script>',
    ]) {
      expect(artifactFileFault(html), ArtifactFileFault.frame, reason: html);
    }
    expect(artifactFileFault('<p>a shadow root, made by attachShadow'), isNull);
  });

  test('the example page of the contract is one Studio takes', () {
    final html = File('../../contracts/studio/example.html').readAsStringSync();
    expect(artifactFileFault(html), isNull);
    final claim = artifactClaimOf(html);
    expect(claim.unread, isFalse);
    expect(claim.title, 'Line temperatures');
    expect(claim.reads, isNotEmpty);
    expect(claim.writes, isNotEmpty);
  });
}
