import 'package:flutter_test/flutter_test.dart';
import 'package:storage/storage.dart';

void main() {
  test('drafts come back in order, and the number goes on', () async {
    final store = InMemoryKeyValueStorage();
    final drafts = Drafts(store);
    final empty = await drafts.read();
    expect(empty.next, 1);
    expect(empty.drafts, isEmpty);

    await drafts.write(next: 2, ids: ['d-1'], changed: {'d-1': 'one'});
    await drafts.write(next: 3, ids: ['d-2', 'd-1'], changed: {'d-2': 'two'});
    final kept = await drafts.read();
    expect(kept.next, 3);
    expect(kept.drafts.entries.map((e) => '${e.key} ${e.value}'), [
      'd-2 two',
      'd-1 one',
    ]);
  });

  test(
    'a draft that is dropped leaves nothing, its number stays used',
    () async {
      final store = InMemoryKeyValueStorage();
      final drafts = Drafts(store);
      await drafts.write(next: 2, ids: ['d-1'], changed: {'d-1': 'one'});
      await drafts.write(next: 2, ids: []);
      expect(await store.get<String>(Drafts.draftKey('d-1')), isNull);
      final kept = await drafts.read();
      expect(kept.next, 2);
      expect(kept.drafts, isEmpty);
    },
  );

  test('an index that does not read is an empty inbox', () async {
    final store = InMemoryKeyValueStorage();
    await store.put(Drafts.key, 'no');
    expect((await Drafts(store).read()).drafts, isEmpty);
  });

  test('an index that broke loses no number and no draft: an id is not '
      'given twice, and no text stays behind', () async {
    for (final broken in ['no', '{"next": "4"}', null]) {
      final store = InMemoryKeyValueStorage();
      final drafts = Drafts(store);
      await drafts.write(
        next: 4,
        ids: ['d-3', 'd-2', 'd-1'],
        changed: {'d-1': 'one', 'd-2': 'two', 'd-3': 'three'},
      );
      await drafts.write(next: 4, ids: ['d-3', 'd-1']);
      if (broken == null) {
        await store.delete(Drafts.key);
      } else {
        await store.put(Drafts.key, broken);
      }
      final kept = await Drafts(store).read();
      expect(kept.next, 4, reason: '$broken');
      expect(kept.drafts.entries.map((e) => '${e.key} ${e.value}'), [
        'd-3 three',
        'd-1 one',
      ]);
      // the next write drops what it does not name
      await Drafts(store).write(next: 5, ids: ['d-4'], changed: {'d-4': '4'});
      for (final gone in ['d-1', 'd-2', 'd-3']) {
        expect(await store.get<String>(Drafts.draftKey(gone)), isNull);
      }
      expect((await Drafts(store).read()).drafts.keys, ['d-4']);
    }
  });

  test(
    'a save with labels keeps who may open the project and its writes',
    () async {
      final store = InMemoryKeyValueStorage();
      await store.put(
        ViewProjects.listKey,
        '[{"id":"a","title":"A","created":1,"access":["engineer"],'
        '"writes":true,"tags":["old"]}]',
      );
      final list = await ViewProjects(store).save(
        const StoredProject(
          id: 'a',
          title: 'B',
          manifest: 'm',
          docs: {'m': ''},
        ),
        nowUs: 2,
        labels: const StoredLabels(tags: ['new'], description: 'd', style: 's'),
      );
      final e = list.single;
      expect(
        [e.title, e.tags, e.description, e.style],
        [
          'B',
          ['new'],
          'd',
          's',
        ],
      );
      expect(e.legacyRoles, ['engineer']);
      expect(e.writes, isTrue);
    },
  );
}
