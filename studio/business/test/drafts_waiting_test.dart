// What the rail counts of the inbox of drafts (ADR 0058, amendment 2).
import 'package:business/redux/app_state.dart';
import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:models/draft.dart';
import 'package:models/draft_change.dart';
import 'package:models/draft_source.dart';
import 'package:models/draft_state.dart';
import 'package:models/inbox_draft.dart';
import 'package:models/json_value.dart';
import 'package:models/workspace.dart';

const _chat = DraftSource.chat(link: 'agent', task: 't1');
const _client = DraftSource.client(name: 'laptop');

InboxDraft _draft(
  String id,
  DraftSource source, {
  bool flow = false,
  DraftState state = DraftState.waiting,
}) => InboxDraft(
  id: id,
  source: source,
  receivedUs: 0,
  state: state,
  draft: Draft(
    title: id,
    project: flow ? null : 'boilers',
    changes: [
      if (flow)
        DraftChange.flow(id: 'f', def: JsonMap.fields(const IMapConst({})))
      else
        const DraftChange.page(page: 'main', title: 'Main', doc: ''),
    ].lock,
  ),
);

void main() {
  test('waiting drafts count at their workspace and at the assistant', () {
    final s = AppState.initial().copyWith.drafts(
      selected: 'b',
      inbox: [
        _draft('a', _chat),
        _draft('b', _client),
        _draft('c', _client, flow: true),
        _draft('d', _chat, state: DraftState.accepted),
      ].lock,
    );
    final drafts = SelectDrafts(s);
    expect(drafts.waitingAt.unlock, {
      Workspace.views: 2,
      Workspace.flows: 1,
      Workspace.assistant: 1,
    });
    expect(drafts.selected?.id, 'b');
    expect(SelectDrafts(AppState.initial()).waitingAt, isEmpty);
  });
}
