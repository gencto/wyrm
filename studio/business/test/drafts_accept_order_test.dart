// Accept of a draft is two writes, the project and the inbox (ADR 0058,
// amendment 2): whatever happens between them, the person's work is kept
// and the draft says what happened.
import 'dart:async';

import 'package:async_redux/async_redux.dart';
import 'package:business/persistor.dart';
import 'package:business/redux/app_state.dart';
import 'package:business/redux/drafts/actions/accept_draft_action.dart';
import 'package:business/redux/drafts/actions/select_draft_action.dart';
import 'package:business/redux/drafts/actions/undo_draft_action.dart';
import 'package:business/redux/view_editor/actions/edit_view_draft_action.dart';
import 'package:business/redux/view_editor/actions/open_view_editor_action.dart';
import 'package:business/redux/view_editor/actions/select_view_part_action.dart';
import 'package:business/redux/views/actions/create_view_project_action.dart';
import 'package:business/wyrm/decode/draft.dart';
import 'package:business/wyrm/decode/kept_draft.dart';
import 'package:business/wyrm/drafts/draft_answer.dart';
import 'package:business/wyrm/drafts/draft_shown.dart';
import 'package:business/wyrm/views/view_editor.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:models/draft_state.dart';
import 'package:models/draft_undo.dart';
import 'package:models/inbox_draft.dart';
import 'package:models/view_project_meta.dart';
import 'package:storage/storage.dart';

import 'support/drafts.dart';
import 'support/fake_wyrm.dart';

/// Studio's storage with what a test makes go wrong in it.
final class _Faulty implements BaseKeyValueStorage {
  final inner = InMemoryKeyValueStorage();

  /// Every write of a key that begins so fails.
  String? failing;

  /// Once a key that begins with [after] was written, so does [failing].
  String? after;
  String? thenFailing;

  /// The next read of [held] is answered with what is there now, but only
  /// when [gate] opens.
  String? held;
  Completer<void>? gate;

  @override
  Future<T?> get<T>(String key) async {
    final wait = key == held ? gate : null;
    if (wait != null) {
      held = null;
    }
    final v = await inner.get<T>(key);
    await wait?.future;
    return v;
  }

  @override
  Future<void> put<T>(String key, T value) async {
    if (failing case final f? when key.startsWith(f)) {
      throw StateError('the disk is full');
    }
    await inner.put(key, value);
    if (after case final a? when key.startsWith(a)) {
      failing = thenFailing;
    }
  }

  @override
  Future<void> delete(String key) => inner.delete(key);

  @override
  Future<void> clear() => inner.clear();
}

void main() {
  late _Faulty settings;
  late Store<AppState> store;
  const id = 'pump-station';
  const file = 'overview.a2ui.jsonl';
  final docsKey = ViewProjects.docsKey(id);

  Store<AppState> open({AppState? initial}) => fakeStore(
    initial: initial,
    settings: settings,
    viewCatalog: smallCatalog,
  );

  setUp(() async {
    settings = _Faulty();
    store = open();
    await store.dispatchAndWait(
      CreateViewProjectAction(const ViewProjectMeta(title: 'Pump station')),
    );
  });

  Future<StoredProject> kept() async =>
      (await ViewProjects(settings.inner).read(id))!;
  InboxDraft draftOf(String d) =>
      store.state.drafts.inbox.firstWhere((x) => x.id == d);
  DraftShown shown() => SelectDrafts(store.state).shown!;
  Future<String> taken(String text) async {
    final base = documentHash((await kept()).docs[file]!);
    final answer = await take(
      store,
      draftJson([pageChange(text, base: base)]),
    );
    return (answer as DraftTaken).id;
  }

  test('the inbox is not written after the project: the draft is accepted '
      'all the same after a restart, with its Undo', () async {
    final before = (await kept()).docs;
    final d = await taken('PROPOSED');
    await store.dispatchAndWait(SelectDraftAction(d));
    settings
      ..after = docsKey
      ..thenFailing = Drafts.key;
    await store.dispatchAndWait(AcceptDraftAction(d));
    expect((await kept()).docs[file], contains('PROPOSED'));

    settings.failing = null;
    store = open(initial: await AppPersistor(settings.inner).readState());
    await store.dispatchAndWait(SelectDraftAction(d));
    expect(draftOf(d).state, DraftState.accepted);
    expect(shown().undo, DraftUndo.possible);
    expect(shown().hold, isNull);
    final again = await Drafts(settings.inner).read();
    expect(keptDraftOf(d, again.drafts[d]!)!.state, DraftState.accepted);

    await store.dispatchAndWait(UndoDraftAction(d));
    expect((await kept()).docs, before);
    expect(draftOf(d).state, DraftState.waiting);
  });

  test('the project is not written: the draft waits as before, here and '
      'after a restart', () async {
    final before = (await kept()).docs;
    final d = await taken('PROPOSED');
    await store.dispatchAndWait(SelectDraftAction(d));
    settings.failing = docsKey;
    await store.dispatchAndWait(AcceptDraftAction(d));
    expect((await kept()).docs, before);
    expect(draftOf(d).state, DraftState.waiting);
    expect(draftOf(d).applied, isNull);
    expect(shown().acceptable, isTrue);

    settings.failing = null;
    store = open(initial: await AppPersistor(settings.inner).readState());
    await store.dispatchAndWait(SelectDraftAction(d));
    expect(draftOf(d).state, DraftState.waiting);
    expect(draftOf(d).applied, isNull);
    expect(shown().acceptable, isTrue);
    await store.dispatchAndWait(AcceptDraftAction(d));
    expect(draftOf(d).state, DraftState.accepted);
  });

  test('the builder that was opening while the store was written gets the '
      'draft too: its next edit keeps it', () async {
    final d = await taken('PROPOSED');
    await store.dispatchAndWait(SelectDraftAction(d));
    // the builder reads the project now, and has it only later
    final gate = settings.gate = Completer<void>();
    settings.held = docsKey;
    final opening = store.dispatchAndWait(OpenViewEditorAction(id));
    final accepting = store.dispatchAndWait(AcceptDraftAction(d));
    await Future<void>.delayed(const Duration(milliseconds: 20));
    expect(store.state.viewEditor.project, isNull);
    gate.complete();
    await Future.wait([opening, accepting]);

    expect(draftOf(d).state, DraftState.accepted);
    expect(store.state.viewEditor.docs[file], contains('PROPOSED'));
    await store.dispatchAndWait(SelectViewPartAction('root'));
    await store.dispatchAndWait(EditViewDraftAction(const ViewEditAdd('Card')));
    expect((await kept()).docs[file], contains('PROPOSED'));
    expect((await kept()).docs[file], contains('card1'));
  });
}
