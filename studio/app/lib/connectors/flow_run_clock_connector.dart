import 'package:async_redux/async_redux.dart';
import 'package:business/redux/app_state.dart';
import 'package:business/redux/clock/actions/tick_clock_action.dart';
import 'package:material_ui/material_ui.dart';

import '../common/every.dart';

/// Moves `clock.now` on every second while Flows shows a run that runs
/// (ADR 0076), so its durations move on with it. Draws [child] and
/// nothing else.
class FlowRunClockConnector extends StatelessWidget {
  const FlowRunClockConnector({required this.child, super.key});

  final Widget child;

  @override
  Widget build(BuildContext context) => StoreConnector<AppState, _Vm>(
    debug: this,
    vm: () => _Factory(this),
    builder: (context, vm) => Every(
      period: const Duration(seconds: 1),
      enabled: vm.ticking,
      onTick: vm.onTick,
      child: child,
    ),
  );
}

/// Factory that creates a view-model for the StoreConnector.
class _Factory extends VmFactory<AppState, FlowRunClockConnector, _Vm>
    with Selectors {
  _Factory(super._connector);

  @override
  _Vm fromStore() => _Vm(
    ticking: flows.follow != null && flows.ticking,
    onTick: () => dispatchSync(TickClockAction()),
  );
}

/// Whether the clock moves (compared) and the tick.
class _Vm extends Vm {
  _Vm({required this.ticking, required this.onTick}) : super(equals: [ticking]);

  final bool ticking;
  final VoidCallback onTick;
}
