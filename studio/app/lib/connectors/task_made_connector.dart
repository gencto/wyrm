import 'package:async_redux/async_redux.dart';
import 'package:business/redux/app_state.dart';
import 'package:material_ui/material_ui.dart';
import 'package:ui/assistant/task_made.dart';

import '../mappers/draft_mappers.dart';
import '../navigation/review_draft_action.dart';
import '../navigation/show_place_action.dart';

/// The drafts and the places of the task on screen, in the conversation of
/// the Assistant tab and of its drawer.
class TaskMadeConnector extends StatelessWidget {
  const TaskMadeConnector({super.key});

  @override
  Widget build(BuildContext context) => StoreConnector<AppState, _Vm>(
    debug: this,
    vm: () => _Factory(this),
    builder: (context, vm) =>
        TaskMade(vm: vm.made, onReview: vm.onReview, onPlace: vm.onPlace),
  );
}

/// Factory that creates a view-model for the StoreConnector.
class _Factory extends VmFactory<AppState, TaskMadeConnector, _Vm>
    with Selectors {
  _Factory(super._connector);

  @override
  _Vm fromStore() {
    final task = shownTask?.id;
    return _Vm(
      task: task,
      made: taskMadeOf(this, task),
      onReview: (draft) => dispatch(ReviewDraftAction(draft)),
      onPlace: task == null
          ? null
          : (n) => dispatch(ShowOfferedPlaceAction(task, n)),
    );
  }
}

class _Vm extends Vm {
  _Vm({
    required this.task,
    required this.made,
    required this.onReview,
    required this.onPlace,
  }) : super(equals: [task, made, onPlace != null]);

  /// The task [onPlace] is of: compared, so its buttons are never another's.
  final String? task;
  final TaskMadeVm made;
  final ValueChanged<String> onReview;
  final ValueChanged<int>? onPlace;
}
