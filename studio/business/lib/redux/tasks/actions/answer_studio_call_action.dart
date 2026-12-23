import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/draft_source.dart';
import 'package:models/mcp_refusal.dart';
import 'package:models/refused_draft.dart';
import 'package:models/studio_call.dart';
import 'package:models/studio_call_op.dart';
import 'package:wyrm_client/wyrm_client.dart';

import '../../../wyrm/decode/decoded.dart';
import '../../../wyrm/decode/draft.dart';
import '../../../wyrm/decode/mcp_args.dart';
import '../../../wyrm/decode/studio_answer.dart';
import '../../../wyrm/decode/studio_call.dart';
import '../../../wyrm/drafts/draft_answer.dart';
import '../../../wyrm/failures.dart';
import '../../../wyrm/mcp/document_reader.dart';
import '../../../wyrm/mcp/kept_projects.dart';
import '../../../wyrm/mcp/places.dart';
import '../../../wyrm/mcp/project_texts.dart';
import '../../../wyrm/mcp/studio_tool.dart';
import '../../../wyrm/studio_calls.dart';
import '../../app_state.dart';
import '../../common/action.dart';
import '../../drafts/actions/take_draft_action.dart';
import 'offer_place_action.dart';
import 'refuse_task_draft_action.dart';

/// Answers the call [call] of task [id]: what the assistant asks this
/// Studio for while it plans (`studio_calls`, ADR 0058, amendment 2, §3).
///
/// Only a task this run of Studio asked for, by the person logged in, is
/// answered; each call once, whatever says twice that it waits
/// (`StudioCalls`). Behind the idle lock the answer is `closed`, and with
/// nobody logged in there is none. Nothing here is accepted, opened or
/// deployed: a draft waits in the inbox, a place is a button.
class AnswerStudioCallAction extends Action {
  AnswerStudioCallAction(this.id, this.call) : super(quiet: true);

  final String id;
  final int call;

  /// The most bytes of a document the assistant reads here; a larger one is
  /// worked on through Studio's MCP server.
  static const int maxRead = 256 * 1024;

  StudioCalls get _calls => deps.studioCalls;

  @override
  Future<AppState?> reduce() async {
    final agent = assistant.agent;
    final user = site.user;
    if (agent == null || user == null || deps.session == null) {
      return null;
    }
    final task = TaskRef(user: user, agent: agent, task: id);
    if (!_calls.answers(task)) {
      _calls.heard(task, call);
      return null;
    }
    final claim = _calls.claim(task, call);
    if (claim == null) {
      return null;
    }
    final since = Stopwatch()..start();
    try {
      final answer = claim.answer ??= await _answer(task, claim);
      if (answer != null) {
        await _send(task, claim, answer, since);
      }
    } on WyrmException catch (e) {
      // the broker is away: heard again, the call is taken up; any other
      // refusal is of a call that waits no more
      if (lostReach(e)) {
        claim.release();
      }
    }
    return null;
  }

  /// Sends [answer], again while the broker does not take it and the call
  /// still waits.
  Future<void> _send(
    TaskRef task,
    StudioCallClaim claim,
    AgentStudioAnswer answer,
    Stopwatch since,
  ) async {
    while (_calls.answers(task) && site.user == task.user) {
      // Asked in the very step that sends, on every try: what holds texts
      // of the projects does not leave after the person switched the
      // reading off, locked Studio or went to another site. That a draft
      // was taken is said all the same, without its faults.
      final no = claim.readsOut ? _withheld(task) : null;
      try {
        await deps.wyrm.agentStudioResult(
          task.key,
          id: call,
          instance: _calls.instance,
          answer: no == null ? answer : claim.bare ?? refusalAnswer(no),
        );
        return;
      } on WyrmException catch (e) {
        if (!lostReach(e) || since.elapsed > StudioCalls.wait) {
          rethrow;
        }
      }
      await Future<void>.delayed(_calls.pause);
    }
  }

  /// The answer to the call; null when there is none to give.
  Future<AgentStudioAnswer?> _answer(
    TaskRef task,
    StudioCallClaim claim,
  ) async {
    if (closedNow(state) case final closed?) {
      return refusalAnswer(closed);
    }
    final record = await deps.wyrm.doc(task.key, '~state');
    switch (studioCallOf(record, call)) {
      case Invalid(:final field, :final reason):
        return refusalAnswer(
          ToolRefused(McpRefusal.invalid, '`$field`: $reason'),
        );
      case Valid(value: null || StudioCall(done: true)):
        return null;
      case Valid(value: final c?):
        try {
          return AgentStudioAnswer.result(await _run(task, c, claim));
        } on ToolRefused catch (no) {
          return refusalAnswer(no);
        } on WyrmException {
          rethrow;
        } on Exception {
          return refusalAnswer(
            const ToolRefused(McpRefusal.failed, 'Studio could not do it now.'),
          );
        }
    }
  }

  Future<Value> _run(TaskRef task, StudioCall c, StudioCallClaim claim) async {
    switch (c.op) {
      case StudioCallOp.projects:
        claim.readsOut = true;
        _mayRead(task);
        final kept = await keptProjects(state, deps);
        _mayRead(task);
        return projectsAnswer(kept);
      case StudioCallOp.read:
        claim.readsOut = true;
        _mayRead(task);
        final ask = DocumentAsk.of(McpArgs.of(c.args, DocumentAsk.names));
        final texts = await projectTexts(state, deps, ask.project);
        _mayRead(task);
        final part = _calls.documents.read(
          texts,
          ask,
          reader: task.key,
          max: maxRead,
        );
        return partAnswer(part);
      case StudioCallOp.draft:
        return draftAnswer(await _draft(task, c, claim));
      case StudioCallOp.open:
        final place = placeOf(McpArgs.of(c.args, placeNames));
        await checkPlace(this, deps, place);
        // the project was read meanwhile: a button that is not on the
        // person's screen is not said to be there
        if (_gone(task) case final gone?) {
          throw gone;
        }
        dispatchSync(OfferPlaceAction(id, place));
        return offeredAnswer;
      case null:
        throw const ToolRefused(
          McpRefusal.invalid,
          'This Studio has no such call.',
        );
    }
  }

  /// Why nothing is done for the task now: nobody is logged in, Studio is
  /// locked, or it shows another site or person than the task is of; null:
  /// go on. The store is read and the broker waited for between any two
  /// askings, so each step that acts asks first.
  ToolRefused? _gone(TaskRef task) =>
      closedNow(state) ??
      (site.user == task.user && assistant.agent == task.agent
          ? null
          : const ToolRefused(
              McpRefusal.locked,
              'The person went to another site in Studio.',
            ));

  /// Why nothing of the projects may leave now; null: it may.
  ToolRefused? _withheld(TaskRef task) =>
      _gone(task) ??
      (assistant.readsProjects
          ? null
          : const ToolRefused(
              McpRefusal.notAllowed,
              'The person does not let the assistant read their projects.',
            ));

  void _mayRead(TaskRef task) {
    if (_withheld(task) case final no?) {
      throw no;
    }
  }

  Future<DraftAnswer> _draft(
    TaskRef task,
    StudioCall c,
    StudioCallClaim claim,
  ) async {
    if (c.bytes > maxDraftBytes) {
      throw const ToolRefused(McpRefusal.tooBig, 'A draft is at most 2 MiB.');
    }
    final String text;
    try {
      text = await deps.wyrm.agentStudioArgs(
        task.key,
        id: call,
        instance: _calls.instance,
        max: maxDraftBytes,
      );
    } on WyrmException catch (e) {
      if (lostReach(e)) {
        rethrow;
      }
      throw const ToolRefused(
        McpRefusal.invalid,
        'The draft did not come whole.',
      );
    }
    final title = await _titleOf(text, claim);
    // Studio may be locked or left since the call came
    if (_gone(task) case final gone?) {
      throw gone;
    }
    final take = TakeDraftAction(
      text,
      source: DraftSource.chat(link: task.agent, task: id),
      // the check of a draft waits for the broker: asked again after it
      still: () => _gone(task) == null,
    );
    await dispatchAndWait(take);
    if (take.answer case DraftTaken(:final id)) {
      claim.bare = AgentStudioAnswer.result(
        draftAnswer(DraftTaken(id, const IListConst([]))),
      );
    }
    if (assistant.agent == task.agent) {
      dispatchSync(
        RefuseTaskDraftAction(id, switch (take.answer) {
          DraftRefused(:final faults) => RefusedDraft(
            title: title,
            faults: faults,
          ),
          DraftTaken() => null,
        }),
      );
    }
    return take.answer;
  }

  /// The title of the draft [text], for its card. With *Let the assistant
  /// read my projects* off a draft makes new things only: the faults of one
  /// that changes a project would tell what is in it.
  Future<String?> _titleOf(String text, StudioCallClaim claim) async {
    switch (draftOf(text)) {
      case DraftUnreadable():
        return null;
      case DraftReadable(:final draft):
        final project = draft.project;
        final known =
            project != null && await projectTexts(state, deps, project) != null;
        // its faults are of texts of the person
        claim.readsOut = known;
        if (known && !assistant.readsProjects) {
          throw const ToolRefused(
            McpRefusal.notAllowed,
            'The person does not let the assistant read their projects, so a '
            'draft makes a new project only. There is one with this id.',
          );
        }
        return draft.title;
    }
  }
}
