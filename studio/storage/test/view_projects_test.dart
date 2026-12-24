import 'package:flutter_test/flutter_test.dart';
import 'package:storage/storage.dart';

StoredProject _project(String id, {String title = 'Plant'}) => StoredProject(
  id: id,
  title: title,
  manifest: '$id.project.json',
  docs: {'$id.project.json': '{"id":"$id"}', 'page.a2ui.jsonl': '{}'},
);

void main() {
  test('an empty storage keeps no project', () async {
    final projects = ViewProjects(InMemoryKeyValueStorage());
    expect(await projects.list(), isEmpty);
    expect(await projects.read('x'), isNull);
  });

  test('the switch of HTML pages in a browser is kept as it was decided; '
      'what is not a yes or a no is a no', () async {
    // ADR 0058: the default is one constant of `models`. The store keeps a
    // decision or nothing.
    final storage = InMemoryKeyValueStorage();
    final projects = ViewProjects(storage);
    final made = await projects.save(_project('a'), nowUs: 10);
    expect(made.single.artifactsInBrowser, isNull);

    await storage.put(
      ViewProjects.listKey,
      '[{"id":"old","title":"Old","created":1},'
      '{"id":"nul","title":"N","created":2,"artifactsInBrowser":null},'
      '{"id":"on","title":"On","created":3,"artifactsInBrowser":true},'
      '{"id":"off","title":"Off","created":4,"artifactsInBrowser":false},'
      '{"id":"text","title":"T","created":5,"artifactsInBrowser":"true"},'
      '{"id":"one","title":"1","created":6,"artifactsInBrowser":1},'
      '{"id":"list","title":"L","created":7,"artifactsInBrowser":[true]}]',
    );
    expect(
      [for (final e in await projects.list()) (e.id, e.artifactsInBrowser)],
      [
        ('old', null),
        ('nul', null),
        ('on', true),
        ('off', false),
        ('text', false),
        ('one', false),
        ('list', false),
      ],
    );

    final off = await projects.setMeta(
      'old',
      const StoredProjectMeta(title: 'Old', artifactsInBrowser: false),
    );
    expect(off.first.artifactsInBrowser, isFalse);
    expect((await projects.list()).first.artifactsInBrowser, isFalse);
  });

  test('projects are listed by the time they were first kept', () async {
    final projects = ViewProjects(InMemoryKeyValueStorage());
    await projects.save(_project('b'), nowUs: 20);
    await projects.save(_project('a'), nowUs: 10);
    final list = await projects.save(_project('c'), nowUs: 30);
    expect([for (final e in list) e.id], ['a', 'b', 'c']);
    expect([for (final e in await projects.list()) e.id], ['a', 'b', 'c']);
  });

  test('saving a project again keeps its created time', () async {
    final projects = ViewProjects(InMemoryKeyValueStorage());
    await projects.save(_project('a'), nowUs: 10);
    await projects.save(_project('b'), nowUs: 20);
    final list = await projects.save(
      _project('a', title: 'Plant 2'),
      nowUs: 99,
    );
    expect(
      [for (final e in list) (e.id, e.title, e.createdUs)],
      [
        ('a', 'Plant 2', 10),
        ('b', 'Plant', 20),
      ],
    );
  });

  test('a project is read back with its documents', () async {
    final projects = ViewProjects(InMemoryKeyValueStorage());
    await projects.save(_project('a'), nowUs: 10);
    final read = await projects.read('a');
    expect(read?.manifest, 'a.project.json');
    expect(read?.docs, {
      'a.project.json': '{"id":"a"}',
      'page.a2ui.jsonl': '{}',
    });
  });

  test('a list that does not read is no list', () async {
    final storage = InMemoryKeyValueStorage();
    await storage.put(ViewProjects.listKey, 'not json');
    expect(await ViewProjects(storage).list(), isEmpty);
  });

  test('a preview keeps the focus only when asked, per project', () async {
    final projects = ViewProjects(InMemoryKeyValueStorage());
    expect(await projects.focused(), isEmpty);

    await projects.setFocused('a', on: true);
    await projects.setFocused('b', on: true);
    await projects.setFocused('a', on: false);
    expect(await projects.focused(), {'b'});
  });

  test('a focus list that does not read keeps no focus', () async {
    final storage = InMemoryKeyValueStorage();
    await storage.put(ViewProjects.focusedKey, '{');
    expect(await ViewProjects(storage).focused(), isEmpty);
  });

  group('versions', () {
    test('a publish copies the draft; an edit after it marks it', () async {
      final projects = ViewProjects(InMemoryKeyValueStorage());
      await projects.save(_project('a'), nowUs: 10, who: 'admin');
      var list = await projects.publish('a', who: 'admin', nowUs: 20);
      expect(list.single.versions.single.number, 1);
      expect(list.single.draftChanged, isFalse);

      final edited = _project('a', title: 'Plant 2');
      edited.docs['page.a2ui.jsonl'] = '{"x":1}';
      list = await projects.save(
        edited,
        nowUs: 30,
        who: 'olena',
        pages: ['Overview'],
      );
      expect(list.single.draftChanged, isTrue);
      expect(list.single.changedBy, 'olena');
      expect(list.single.pages, ['Overview']);
      expect(
        (await projects.readVersion('a', 1))?.docs['page.a2ui.jsonl'],
        '{}',
      );

      list = await projects.publish('a', who: 'olena', nowUs: 40);
      expect([for (final v in list.single.versions) v.number], [1, 2]);
      expect(list.single.draftChanged, isFalse);
    });

    test('the same documents again leave the draft as published', () async {
      final projects = ViewProjects(InMemoryKeyValueStorage());
      await projects.save(_project('a'), nowUs: 10);
      await projects.publish('a', who: 'admin', nowUs: 20);
      final list = await projects.save(_project('a'), nowUs: 30);
      expect(list.single.draftChanged, isFalse);
    });

    test('nothing is published of a project that is not kept', () async {
      final projects = ViewProjects(InMemoryKeyValueStorage());
      expect(await projects.publish('x', who: 'admin', nowUs: 1), isEmpty);
    });
  });

  test('labels change without the documents and survive a save', () async {
    final projects = ViewProjects(InMemoryKeyValueStorage());
    await projects.save(_project('a'), nowUs: 10);
    await projects.setMeta(
      'a',
      const StoredProjectMeta(
        title: 'Pump station',
        tags: ['line2', 'water'],
        description: 'North',
        style: 'night',
        groups: ['OT-Engineers'],
      ),
    );
    final e = (await projects.save(_project('a'), nowUs: 20)).single;
    expect(e.tags, ['line2', 'water']);
    expect((e.description, e.style), ('North', 'night'));
    expect(e.groups, ['OT-Engineers']);
    expect(e.legacyRoles, isEmpty);
    expect(e.createdUs, 10);
  });

  group('a role list kept before groups', () {
    Future<ViewProjects> keptWithRoles(String access) async {
      final storage = InMemoryKeyValueStorage();
      await storage.put(
        ViewProjects.listKey,
        '[{"id":"a","title":"Plant","created":5,$access}]',
      );
      await storage.put(
        ViewProjects.docsKey('a'),
        '{"id":"a","title":"Plant","manifest":"a.project.json",'
        '"docs":{"a.project.json":"{}"}}',
      );
      return ViewProjects(storage);
    }

    test('is never read as groups', () async {
      final projects = await keptWithRoles('"access":["operator"]');
      final e = (await projects.list()).single;
      expect(e.groups, isEmpty);
      expect(e.legacyRoles, ['operator']);
    });

    test('stays through a save and a publish', () async {
      final projects = await keptWithRoles('"access":["operator"]');
      await projects.save(_project('a'), nowUs: 10);
      final list = await projects.publish('a', who: 'admin', nowUs: 20);
      expect(list.single.legacyRoles, ['operator']);
      expect((await projects.list()).single.legacyRoles, ['operator']);
    });

    test('is dropped when the details are saved', () async {
      final projects = await keptWithRoles('"access":["operator"]');
      await projects.setMeta('a', const StoredProjectMeta(title: 'Plant'));
      final e = (await projects.list()).single;
      expect(e.legacyRoles, isEmpty);
      expect(e.groups, isEmpty);
    });

    test('is not read beside groups', () async {
      final projects = await keptWithRoles(
        '"groups":["OT-Engineers"],"access":["operator"]',
      );
      final e = (await projects.list()).single;
      expect(e.groups, ['OT-Engineers']);
      expect(e.legacyRoles, isEmpty);
    });
  });

  test('an entry written before the builder still reads', () async {
    final storage = InMemoryKeyValueStorage();
    await storage.put(
      ViewProjects.listKey,
      '[{"id":"a","title":"Plant","created":5}]',
    );
    final e = (await ViewProjects(storage).list()).single;
    expect(e.id, 'a');
    expect(e.tags, isEmpty);
    expect(e.versions, isEmpty);
    expect(e.draftChanged, isFalse);
  });

  test('a removed project leaves nothing behind', () async {
    final projects = ViewProjects(InMemoryKeyValueStorage());
    await projects.save(_project('a'), nowUs: 10);
    await projects.save(_project('b'), nowUs: 11);
    await projects.publish('a', who: 'admin', nowUs: 20);
    await projects.setFocused('a', on: true);

    final list = await projects.remove('a');
    expect([for (final e in list) e.id], ['b']);
    expect(await projects.read('a'), isNull);
    expect(await projects.readVersion('a', 1), isNull);
    expect(await projects.focused(), isEmpty);
  });

  test('a publication is taken back and given again', () async {
    final projects = ViewProjects(InMemoryKeyValueStorage());
    await projects.save(_project('a'), nowUs: 10);
    expect((await projects.unpublish('a')).single.withdrawn, isFalse);

    await projects.publish('a', who: 'admin', nowUs: 20);
    var e = (await projects.unpublish('a')).single;
    expect(e.withdrawn, isTrue);
    expect(e.versions, hasLength(1));
    expect(await projects.readVersion('a', 1), isNotNull);

    e = (await projects.publish('a', who: 'admin', nowUs: 30)).single;
    expect(e.withdrawn, isFalse);
    expect([for (final v in e.versions) v.number], [1, 2]);
  });

  test('a project only shows until it is let set values', () async {
    final projects = ViewProjects(InMemoryKeyValueStorage());
    expect(
      (await projects.save(_project('a'), nowUs: 10)).single.writes,
      isFalse,
    );
    final e = (await projects.setMeta(
      'a',
      const StoredProjectMeta(title: 'Plant', writes: true),
    )).single;
    expect(e.writes, isTrue);
  });
}
