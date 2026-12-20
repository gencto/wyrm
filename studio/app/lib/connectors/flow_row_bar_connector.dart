import 'package:async_redux/async_redux.dart';
import 'package:business/redux/app_state.dart';
import 'package:business/redux/flow_editor/actions/show_repeat_row_action.dart';
import 'package:material_ui/material_ui.dart';
import 'package:ui/flows/flow_row_bar.dart';

import '../mappers/flow_progress_mappers.dart';

/// The row bar of the flow editor (flow-editor.md §20): while the block a
/// `repeat` runs is open at a row, the row, its label, how its instance
/// runs, and the picker that shows another row; nothing otherwise.
class FlowRowBarConnector extends StatelessWidget {
  const FlowRowBarConnector({super.key});

  @override
  Widget build(BuildContext context) => StoreConnector<AppState, _Vm>(
    debug: this,
    vm: () => _Factory(this),
    builder: (context, vm) => switch (vm.bar) {
      final bar? => FlowRowBar(vm: bar, onRow: vm.onRow),
      null => const SizedBox.shrink(),
    },
  );
}

/// Factory that creates a view-model for the StoreConnector.
class _Factory extends VmFactory<AppState, FlowRowBarConnector, _Vm>
    with Selectors {
  _Factory(super._connector);

  @override
  _Vm fromStore() => _Vm(
    bar: flowEditor.rowBar?.vm,
    onRow: (row) => dispatchSync(ShowRepeatRowAction(row)),
  );
}

/// The bar as it is drawn ([bar]: compared; null, none) and the picker.
class _Vm extends Vm {
  _Vm({required this.bar, required this.onRow}) : super(equals: [bar]);

  final FlowRowBarVm? bar;
  final ValueChanged<int> onRow;
}
