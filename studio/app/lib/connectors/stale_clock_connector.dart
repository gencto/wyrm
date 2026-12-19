import 'package:async_redux/async_redux.dart';
import 'package:business/redux/app_state.dart';
import 'package:business/redux/clock/actions/tick_clock_action.dart';
import 'package:material_ui/material_ui.dart';

import '../common/every.dart';

/// Moves `clock.now` on every 30 s while what Studio shows is not live
/// (the gateway is lost, or the site on screen does not answer), so the
/// age that a banner tells ("3 min ago") moves on with it
/// (docs/design/specs/offline.md §2). Draws [child] and nothing else.
class StaleClockConnector extends StatelessWidget {
  const StaleClockConnector({required this.child, super.key});

  final Widget child;

  @override
  Widget build(BuildContext context) => StoreConnector<AppState, _Vm>(
    debug: this,
    vm: () => _Factory(this),
    builder: (context, vm) => Every(
      period: const Duration(seconds: 30),
      enabled: vm.stale,
      onTick: vm.onTick,
      child: child,
    ),
  );
}

class _Factory extends VmFactory<AppState, StaleClockConnector, _Vm>
    with Selectors {
  _Factory(super._connector);

  @override
  _Vm fromStore() => _Vm(
    stale: site.viewedStale != null,
    onTick: () => dispatchSync(TickClockAction()),
  );
}

class _Vm extends Vm {
  _Vm({required this.stale, required this.onTick}) : super(equals: [stale]);

  /// What is shown is not live: the clock moves on.
  final bool stale;
  final VoidCallback onTick;
}
