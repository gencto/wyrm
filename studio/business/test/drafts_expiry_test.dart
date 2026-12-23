// How long the inbox keeps a draft and how many wait (ADR 0058, amendment
// 2): 7 days and 20, whenever the inbox is looked at or acted on.
import 'package:async_redux/async_redux.dart';
import 'package:business/redux/app_state.dart';
import 'package:business/redux/drafts/actions/accept_draft_action.dart';
import 'package:business/redux/drafts/actions/guards_drafts.dart';
import 'package:business/redux/drafts/actions/select_draft_action.dart';
import 'package:business/redux/drafts/actions/undo_draft_action.dart';
import 'package:business/redux/views/actions/create_view_project_action.dart';
import 'package:business/wyrm/decode/draft.dart';
import 'package:business/wyrm/drafts/draft_answer.dart';
import 'package:business/wyrm/drafts/inbox.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:models/draft_state.dart';
import 'package:models/view_project_meta.dart';
import 'package:storage/storage.dart';

import 'support/drafts.dart';
import 'support/fake_wyrm.dart';

void main() {
  late InMemoryKeyValueStorage settings;
  late Store<AppState> store;
  late DateTime now;
  const id = 'pump-station';
  const file = 'overview.a2ui.jsonl';

  setUp(() async {
    settings = InMemoryKeyValueStorage();
    now = DateTime.utc(2026, 12, 5, 10);
    store = fakeStore(
      settings: settings,
      clock: () => now,
      viewCatalog: smallCatalog,
    );
    await store.dispatchAndWait(
      CreateViewProjectAction(const ViewProjectMeta(title: 'Pump station')),
    );
  });

  Future<Map<String, String>> docs() async =>
      (await ViewProjects(settings).read(id))!.docs;
  Future<String> taken(Map<String, Object?> change) async =>
      ((await take(store, draftJson([change]))) as DraftTaken).id;
  Future<String> proposed() async => taken(
    pageChange('PROPOSED', base: documentHash((await docs())[file]!)),
  );
  int waiting() => SelectDrafts(store.state).waiting;

  test('a draft older than 7 days is gone when the inbox is shown, from the '
      'store too', () async {
    final d = await proposed();
    now = now.add(draftKept - const Duration(minutes: 1));
    await store.dispatchAndWait(SelectDraftAction());
    expect(store.state.drafts.selected, d);

    now = now.add(const Duration(minutes: 2));
    await store.dispatchAndWait(SelectDraftAction());
    expect(store.state.drafts.inbox, isEmpty);
    expect(store.state.drafts.selected, isNull);
    expect((await Drafts(settings).read()).drafts, isEmpty);
    expect(await settings.get<String>(Drafts.draftKey(d)), isNull);
  });

  test(
    'a draft that got older than 7 days on screen is not accepted',
    () async {
      final before = await docs();
      final d = await proposed();
      await store.dispatchAndWait(SelectDraftAction(d));
      now = now.add(draftKept + const Duration(minutes: 1));
      await store.dispatchAndWait(AcceptDraftAction(d));
      expect(await docs(), before);
      expect(store.state.drafts.inbox, isEmpty);
      expect((await Drafts(settings).read()).drafts, isEmpty);
    },
  );

  test('a pick of a draft that is gone picks no other by the hand of the '
      'person: Accept of what is shown instead waits a moment', () async {
    final old = await proposed();
    now = now.add(const Duration(days: 6));
    final fresh = await taken(pageChange('P', page: 'p', title: 'P'));
    now = now.add(const Duration(days: 2));
    await store.dispatchAndWait(SelectDraftAction(old));
    expect(store.state.drafts.inbox.map((d) => d.id), [fresh]);
    expect(store.state.drafts.selected, fresh);
    expect(store.state.drafts.guard, isNotNull);
    await store.dispatchAndWait(AcceptDraftAction(fresh));
    expect(store.state.drafts.inbox.single.state, DraftState.waiting);
  });

  test('Accept decides on what is on screen when it is pressed, not on what '
      'comes a moment later', () async {
    final d = await proposed();
    await store.dispatchAndWait(SelectDraftAction(d));
    final accepting = store.dispatchAndWait(AcceptDraftAction(d));
    // the page comes to the front by no hand right after the press
    store.dispatchSync(GuardDraftsAction());
    await accepting;
    expect(store.state.drafts.inbox.single.state, DraftState.accepted);
  });

  test('Undo while $maxWaitingDrafts drafts wait gives the project back and '
      'leaves no more waiting: the draft is declined', () async {
    final before = await docs();
    final d = await proposed();
    await store.dispatchAndWait(SelectDraftAction(d));
    await store.dispatchAndWait(AcceptDraftAction(d));
    expect((await docs())[file], contains('PROPOSED'));
    for (var i = 0; i < maxWaitingDrafts; i++) {
      await taken(pageChange('P$i', page: 'p$i', title: 'P$i'));
    }
    expect(waiting(), maxWaitingDrafts);

    await store.dispatchAndWait(UndoDraftAction(d));
    expect(await docs(), before);
    expect(waiting(), maxWaitingDrafts);
    final undone = store.state.drafts.inbox.firstWhere((x) => x.id == d);
    expect(undone.state, DraftState.declined);
    expect(undone.applied, isNull);
  });

  test('Undo with room in the inbox makes the draft wait again', () async {
    final d = await proposed();
    await store.dispatchAndWait(SelectDraftAction(d));
    await store.dispatchAndWait(AcceptDraftAction(d));
    await store.dispatchAndWait(UndoDraftAction(d));
    expect(
      store.state.drafts.inbox.single.state,
      DraftState.waiting,
    );
  });
}
