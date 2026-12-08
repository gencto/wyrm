// A project's menu in the builder (docs/design/specs/views-builder.md):
// pages, groups of pages, and one item per child of a node.
import 'package:async_redux/async_redux.dart';
import 'package:business/redux/app_state.dart';
import 'package:business/redux/view_editor/actions/edit_view_draft_action.dart';
import 'package:business/redux/view_editor/actions/open_view_editor_action.dart';
import 'package:business/redux/view_editor/actions/select_view_menu_item_action.dart';
import 'package:business/redux/view_editor/actions/set_view_editor_page_action.dart';
import 'package:business/redux/views/actions/create_view_project_action.dart';
import 'package:business/wyrm/decode/view_project.dart';
import 'package:business/wyrm/views/view_editor.dart';
import 'package:business/wyrm/views/view_menu.dart';
import 'package:business/wyrm/views/view_project.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:models/view_project_meta.dart';
import 'package:models/view_project_template.dart';
import 'package:storage/storage.dart';

import 'support/fake_wyrm.dart';
import 'support/view_samples.dart';

String shape(List<ViewNavDef> nav) => [
  for (final n in nav)
    if (n.label == null)
      '${n.page}${n.each == null ? '' : '*${n.each}'}'
    else if (n.each != null)
      '${n.label}[${n.page}*${n.each}]'
    else
      '${n.label}[${n.children.map((c) => c.page).join(',')}]',
].join(' ');

void main() {
  const a = ViewNavDef(page: 'a');
  const b = ViewNavDef(page: 'b');
  const g = ViewNavDef(
    label: 'G',
    children: [ViewNavDef(page: 'c')],
  );

  test('a page goes to the end, or into the picked group', () {
    expect(shape(menuAddPage([a], 'b', null).nav), 'a b');
    final into = menuAddPage([a, g], 'b', const MenuPath(1));
    expect(shape(into.nav), 'a G[c,b]');
    expect(into.picked?.text, '1/1');
    expect(menuAddGroup([a], 'G').picked?.text, '1');
  });

  test('entries move among their neighbours and are removed', () {
    expect(shape(menuMove([a, b, g], const MenuPath(2), -2)!.nav), 'G[c] a b');
    expect(shape(menuMove([a, b, g], const MenuPath(0), 1)!.nav), 'b a G[c]');
    expect(menuMove([a, b], const MenuPath(0), -1), isNull);
    const two = ViewNavDef(label: 'G', children: [a, b]);
    final moved = menuMove([two], const MenuPath(0, 0), 1)!;
    expect(shape(moved.nav), 'G[b,a]');
    expect(moved.picked?.text, '0/1');
    expect(shape(menuRemove([two], const MenuPath(0, 0))!.nav), 'G[b]');
    expect(shape(menuRemove([a, g], const MenuPath(1))!.nav), 'a');
  });

  test('a page goes into the group before it, and comes out again', () {
    final nested = menuNest([g, a], const MenuPath(1))!;
    expect(shape(nested.nav), 'G[c,a]');
    expect(nested.picked?.text, '0/1');
    final out = menuNest(nested.nav, const MenuPath(0, 0))!;
    expect(shape(out.nav), 'G[a] c');
    expect(menuNest([a, b], const MenuPath(1)), isNull);
    expect(menuNest([g], const MenuPath(0)), isNull);
  });

  test('one item per child: a page, and a group of a page', () {
    final each = menuEach([a], const MenuPath(0), param: 'device')!;
    expect(shape(each.nav), 'a*device');
    expect(shape(menuEach(each.nav, const MenuPath(0))!.nav), 'a');
    final group = menuEach(
      [g],
      const MenuPath(0),
      page: 'device',
      param: 'device',
    )!;
    expect(shape(group.nav), 'G[device*device]');
    expect(shape(menuEach(group.nav, const MenuPath(0))!.nav), 'G[]');
  });

  test('every shape is written to the manifest and read back', () {
    const manifest =
        '{"wyrm_views":1,"id":"p","title":"P","pages":[ '
        '{"id":"a","title":"A","doc":"a.jsonl"}, '
        '{"id":"d","title":"D {x}","doc":"d.jsonl", '
        '"params":{"x":{"under":"wy/s/n"}}}]}';
    const nav = [
      ViewNavDef(page: 'a'),
      ViewNavDef(page: 'd', each: 'x'),
      ViewNavDef(
        label: 'G',
        children: [ViewNavDef(page: 'a')],
      ),
      ViewNavDef(label: 'E', page: 'd', each: 'x'),
      ViewNavDef(label: 'Empty'),
    ];
    final back = viewProjectOf(manifestWithNav(manifest, nav)!).nav;
    expect(shape(back), 'a d*x G[a] E[d*x] Empty[]');
    expect(manifestWithNav('nope', nav), isNull);
  });

  group('in the builder', () {
    Future<Store<AppState>> editor() async {
      final store = fakeStore(settings: InMemoryKeyValueStorage());
      await store.dispatchAndWait(
        CreateViewProjectAction(
          const ViewProjectMeta(title: 'North plant'),
          template: ViewProjectTemplate.demoPlant,
          bundle: SampleBundle(),
        ),
      );
      await store.dispatchAndWait(OpenViewEditorAction('north-plant'));
      return store;
    }

    Future<void> edit(Store<AppState> store, ViewEdit e) =>
        store.dispatchAndWait(EditViewDraftAction(e));

    String menu(Store<AppState> store) =>
        shape(editorProjectOf(store.state.viewEditor)!.nav);

    test(
      'the demo menu is edited, undone, and the pages say what they are',
      () async {
        final store = await editor();
        expect(menu(store), 'overview BACnet devices[device*device]');
        final of = SelectViewEditor(store.state);
        expect(of.menuRows.map((r) => r.text), ['Overview', 'BACnet devices']);
        expect([for (final p in of.pageInfos) p.id], ['overview', 'device']);
        expect([for (final p in of.pageInfos) p.home], [true, false]);
        expect(of.pageInfos.last.params.keys, ['device']);
        expect(of.pageInfos.first.elements, greaterThan(3));

        await edit(store, const MenuEditAddGroup('Sites'));
        expect(store.state.viewEditor.menuPicked, '2');
        await edit(store, const MenuEditAddPage());
        expect(
          menu(store),
          'overview BACnet devices[device*device] Sites[overview]',
        );
        expect(store.state.viewEditor.menuPicked, '2/0');

        store
          ..dispatchSync(SetViewEditorPageAction('device'))
          ..dispatchSync(SelectViewMenuItemAction('2'));
        await edit(store, const MenuEditEach(on: true));
        expect(
          menu(store),
          'overview BACnet devices[device*device] Sites[device*device]',
        );
        expect(SelectViewEditor(store.state).stageParam, 'device');

        await edit(store, const MenuEditRemove());
        expect(menu(store), 'overview BACnet devices[device*device]');
        expect(store.state.viewEditor.menuPicked, isNull);

        final before = store.state.viewEditor;
        await edit(store, const MenuEditRemove());
        expect(identical(store.state.viewEditor, before), isTrue);
      },
    );
  });
}
