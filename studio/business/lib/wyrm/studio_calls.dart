import 'dart:math';

import 'package:equatable/equatable.dart';
import 'package:models/draft_state.dart';
import 'package:wyrm_client/wyrm_client.dart';

import 'mcp/document_reader.dart';

/// What this run of Studio knows of the assistant's calls (ADR 0058,
/// amendment 2, §3): which tasks it asked for, which of their calls it
/// answered, and which drafts the assistant heard the outcome of. It is in
/// memory only and ends with the session: another run of Studio is another
/// [instance].
final class StudioCalls {
  StudioCalls({this.pause = const Duration(seconds: 2), Random? random})
    : instance = _hex(random ?? Random.secure());

  static String _hex(Random random) => [
    for (var i = 0; i < 16; i++)
      random.nextInt(256).toRadixString(16).padLeft(2, '0'),
  ].join();

  /// This run of Studio, as its asks name it: the agent link takes answers
  /// from it alone.
  final String instance;

  /// Between two tries to send an answer the broker did not take.
  final Duration pause;

  /// How long the agent link waits for an answer.
  static const wait = Duration(seconds: 60);

  /// How far the assistant read which project.
  var documents = DocumentReader();

  final _asked = <TaskRef>{};
  final _early = <TaskRef, int>{};
  final _claims = <TaskRef, Map<int, StudioCallClaim>>{};
  final _told = <String, DraftState>{};

  /// This Studio asked for [task]. The call of it that was heard before, if
  /// any: the task's value may come before the answer to the ask.
  int? asked(TaskRef task) {
    _asked.add(task);
    return _early.remove(task);
  }

  /// The calls of [task] are this Studio's to answer.
  bool answers(TaskRef task) => _asked.contains(task);

  /// The call [id] of [task], which this Studio did not ask for, or not
  /// yet.
  void heard(TaskRef task, int id) => _early[task] = id;

  /// Takes the call [id] of [task] to answer it; null when it is being
  /// answered or was.
  StudioCallClaim? claim(TaskRef task, int id) {
    final claim = (_claims[task] ??= {}).putIfAbsent(
      id,
      StudioCallClaim._,
    );
    if (claim._taken) {
      return null;
    }
    claim._taken = true;
    return claim;
  }

  /// The person did [state] with the draft [id], and the assistant knows.
  void told(String id, DraftState state) => _told[id] = state;

  bool knows(String id, DraftState state) => _told[id] == state;

  /// The session is over.
  void end() {
    documents = DocumentReader();
    _asked.clear();
    _early.clear();
    _claims.clear();
    _told.clear();
  }
}

/// A task of an agent link, and who asked.
final class TaskRef extends Equatable {
  const TaskRef({required this.user, required this.agent, required this.task});

  final String user;
  final String agent;
  final String task;

  /// The key of its node.
  String get key => '$agent/tasks/$task';

  @override
  List<Object?> get props => [user, agent, task];
}

/// One call being answered. The answer is made once: what is sent again
/// after a lost connection is the same one, so a draft is taken once.
final class StudioCallClaim {
  StudioCallClaim._();

  var _taken = false;

  AgentStudioAnswer? answer;

  /// The answer holds what is in the person's projects: whether it may
  /// leave is asked again each time it is sent.
  var readsOut = false;

  /// What is said when it may not: that a draft was taken, and no more.
  /// Null: a refusal.
  AgentStudioAnswer? bare;

  /// It was not sent: heard again, it is taken up where it stands.
  void release() => _taken = false;
}
