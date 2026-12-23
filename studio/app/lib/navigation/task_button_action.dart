import 'package:async_redux/async_redux.dart';
import 'package:business/redux/app_state.dart';
import 'package:business/redux/assistant/actions/ask_agent_action.dart';
import 'package:business/redux/assistant/actions/set_drawer_action.dart';
import 'package:business/redux/nodes/actions/open_trend_action.dart';
import 'package:business/redux/nodes/actions/select_node_action.dart';
import 'package:business/redux/tasks/actions/approve_task_action.dart';
import 'package:business/redux/tasks/actions/open_task_action.dart';
import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:ui/assistant/task_card.dart';

import '../mappers/assistant_shown.dart';
import 'app_router.dart';
import 'go_after_action.dart';

/// What button [b] of the task's card starts at once: what it names (a
/// task, a node, a point) is on the button, and Approve signs what is on
/// screen now ([shown]: the plan and the ticks). Null: nothing, or its
/// dialog asks first and starts it.
ReduxAction<AppState>? taskButtonAction(
  TaskButtonVm b,
  AssistantShown shown,
) => switch (b.button) {
  TaskButton.approve => switch (shown.taskId) {
    final id? => ApproveTaskAction(
      id,
      plan: shown.planHash,
      steps: (shown.tickedSteps ?? const IListConst([])).unlockView,
    ),
    null => null,
  },
  TaskButton.followUp => AskAgentAction(text: b.says, parent: b.name),
  TaskButton.replacement => OpenTaskAction(b.name),
  TaskButton.explorer => GoAfterAction(const ExplorerRoute(), [
    SelectNodeAction(b.name),
  ]),
  TaskButton.trend => GoAfterAction(const ExplorerRoute(), [
    SetDrawerAction(open: false),
    OpenTrendAction(b.name),
  ]),
  TaskButton.reject || TaskButton.cancel || TaskButton.save => null,
};
