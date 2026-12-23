import 'dart:convert';

import 'package:async_redux/async_redux.dart';
import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/agent_task.dart';
import 'package:models/ask_field.dart';
import 'package:models/draft_state.dart';
import 'package:models/error_hint.dart';
import 'package:models/error_kind.dart';
import 'package:models/inbox_draft.dart';
import 'package:models/task_event.dart';
import 'package:models/task_event_kind.dart';
import 'package:wyrm_client/wyrm_client.dart';

import '../../../wyrm/decode/mcp_args.dart' show idPattern;
import '../../../wyrm/decode/view_draft.dart' show viewCatalogId;
import '../../../wyrm/failures.dart';
import '../../../wyrm/studio_calls.dart';
import '../../app_state.dart';
import '../../common/action.dart';
import '../../tasks/actions/add_task_event_action.dart';
import '../../tasks/actions/add_tasks_action.dart';
import '../../tasks/actions/answer_studio_call_action.dart';
import '../../tasks/actions/retrieve_task_record_action.dart';
import '../../tasks/task_rows.dart';

/// `<agent>` ▸ `ask {task}` (write): a stream of `{task, state}` then
/// `{task, event, text}` rows (`text` from the model, `tool` it used to
/// read, `state` it reached). Each row becomes an event of the task, so
/// the conversation fills as the agent works.
///
/// With [text] the ask is that text, with [context] its keys, and the
/// draft and the `@` chips in the box stay; without it the ask is the
/// draft with the chips as its context, and both are cleared once the ask
/// is taken. With [parent] it follows that task (`ask {task, parent,
/// context}`, ADR 0049 §9): the model gets the parent's ask, plan and
/// results, and a parent that waits for approval or an answer is replaced
/// by the new task.
///
/// To a link that takes it, the ask names this Studio ([_studio]), so the
/// model may ask it for the person's projects and hand it drafts, and says
/// what became of a draft of the tasks it follows ([_outcome]; ADR 0058,
/// amendment 2, §3).
class AskAgentAction extends Action with TaskRows, NonReentrant, WaitingAction {
  AskAgentAction({this.text, this.parent, this.context});

  final String? text;
  final String? parent;
  final List<String>? context;

  @override
  Future<AppState?> reduce() async {
    final agent = assistant.agent;
    final ask = (text ?? assistant.draft ?? '').trim();
    if (agent == null) {
      throw StudioException.hinted(
        ErrorKind.gone,
        const ErrorHint.noAssistant(),
        call: const .known(.ask),
        subject: .assistant,
      );
    }
    if (ask.isEmpty) {
      return null;
    }
    String? id;
    final outcome = _outcome(agent);
    // the answer to a call, sent while the ask's own stream is open
    Future<ActionStatus>? early;
    try {
      final keys = context ?? (text == null ? assistant.chips.toList() : []);
      await for (final r in deps.wyrm.agentAsk(
        agent,
        ask,
        parent: parent,
        context: keys,
        studio: _studio(),
        draft: switch (outcome) {
          final d? => AgentDraftOutcome(
            id: d.id,
            accepted: d.state == DraftState.accepted,
            said: d.said,
          ),
          null => null,
        },
      )) {
        final task = r.taskId;
        // another site was viewed meanwhile: its table is not this agent's
        if (assistant.agent != agent) {
          continue;
        }
        if (id == null) {
          id = task;
          if (outcome != null) {
            deps.studioCalls.told(outcome.id, outcome.state);
          }
          early = _mine(agent, task);
          // the task, its first line and its selection are one change on
          // screen: the first two do not notify, the third does
          dispatchSync(
            AddTasksAction(
              [
                AgentTask(
                  id: task,
                  ask: ask,
                  owner: site.user ?? '',
                  parent: parent,
                ),
              ].lock,
            ),
            notify: false,
          );
          dispatchSync(
            AddTaskEventAction(
              task,
              TaskEvent(
                kind: TaskEventKind.ask,
                text: ask,
                time: DateTime.now(),
              ),
            ),
            notify: false,
          );
          // The ask is taken: the box is free for the next one.
          dispatchSync(_Taken(task, clear: text == null));
        }
        takeTaskRow(task, r);
      }
      await rowReads();
      await early;
    } on WyrmException catch (e) {
      // the reads the rows started end before the refusal is said
      await rowReads();
      if (id != null) {
        dispatchSync(
          AddTaskEventAction(
            id,
            TaskEvent(
              kind: TaskEventKind.error,
              text: e.message,
              time: DateTime.now(),
            ),
          ),
        );
      }
      throw StudioException.refused(
        e,
        key: agent,
        call: const .known(.ask),
        subject: .assistant,
        write: true,
      );
    }
    if (id != null && assistant.agent == agent) {
      // where the task stands now that its stream is over
      await dispatchAndWait(RetrieveTaskRecordAction(id));
    }
    if (id == null && assistant.agent == agent) {
      // The stream ended without naming a task: nothing was started, and
      // the ask stays in the box (an agent without its API key does this).
      throw StudioException.hinted(
        ErrorKind.broker,
        const ErrorHint.assistantNoTask(),
        key: agent,
        call: const .known(.ask),
        subject: .assistant,
      );
    }
    return null;
  }

  /// [task] is asked from here: its calls are this Studio's to answer, one
  /// that was heard before this answer at once.
  Future<ActionStatus>? _mine(String agent, String task) {
    final user = site.user;
    if (user == null || !assistant.asks.contains(AskField.studio)) {
      return null;
    }
    final call = deps.studioCalls.asked(
      TaskRef(user: user, agent: agent, task: task),
    );
    return call == null
        ? null
        : dispatchAndWait(AnswerStudioCallAction(task, call));
  }

  /// This Studio and the names of what is on screen, never a text; null for
  /// a link that does not know the field. The names of a project go only
  /// when the assistant may read it. A name the link would not take is
  /// left out: it would refuse the whole ask.
  AgentStudio? _studio() {
    if (!assistant.asks.contains(AskField.studio)) {
      return null;
    }
    final read = assistant.readsProjects;
    final open = read && viewEditor.project != null;
    return AgentStudio(
      instance: deps.studioCalls.instance,
      catalog: viewCatalogId,
      read: read,
      project: open ? _name(viewEditor.project) : null,
      page: open ? _name(viewEditor.page) : null,
      selection: open ? _part(viewEditor.selected) : null,
      flow: _name(flowOnScreen),
    );
  }

  static String? _name(String? s) =>
      s != null && idPattern.hasMatch(s) ? s : null;

  static String? _part(String? s) =>
      s != null && utf8.encode(s).length <= 256 ? s : null;

  /// The oldest draft of the tasks this ask follows that the person
  /// accepted or declined and the assistant was not told of; one goes with
  /// each ask.
  InboxDraft? _outcome(String agent) => assistant.asks.contains(AskField.draft)
      ? draftsDecided(
          agent,
          parent,
        ).where((d) => !deps.studioCalls.knows(d.id, d.state)).firstOrNull
      : null;
}

/// The task [id] the ask started is selected; with [clear] the draft and
/// the `@` chips that went with it are cleared, in the same state.
class _Taken extends Action {
  _Taken(this.id, {required this.clear});

  final String id;
  final bool clear;

  @override
  AppState reduce() {
    final selected = state.copyWith.tasks(selectedTask: id);
    return clear
        ? selected.copyWith.assistant(
            draft: null,
            chips: const IListConst([]),
          )
        : selected;
  }
}
