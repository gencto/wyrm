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
    expect([for (final e in list) (e.id, e.title, e.createdUs)], [
      ('a', 'Plant 2', 10),
      ('b', 'Plant', 20),
    ]);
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
}
