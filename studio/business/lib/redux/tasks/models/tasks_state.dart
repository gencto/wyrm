import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:freezed_annotation/freezed_annotation.dart';
import 'package:models/agent_task.dart';
import 'package:models/refused_draft.dart';
import 'package:models/task_event.dart';

import '../../../wyrm/mcp/studio_host.dart';

part 'tasks_state.freezed.dart';

@freezed
abstract class TasksState with _$TasksState {
  const factory TasksState({
    @Default(IMapConst({})) IMap<String, AgentTask> table,
    @Default(IListConst([])) IList<String> view,
    String? selectedTask,
    @Default(IMapConst({})) IMap<String, IList<TaskEvent>> events,

    /// By task: its last draft, when Studio did not take it.
    @Default(IMapConst({})) IMap<String, RefusedDraft> refusedDrafts,

    /// By task: what the assistant proposes to open.
    @Default(IMapConst({})) IMap<String, IList<StudioPlace>> offers,
  }) = _TasksState;
}
