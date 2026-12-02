import 'package:async_redux/async_redux.dart';
import 'package:business/redux/app_state.dart';
import 'package:business/redux/clock/actions/tick_clock_action.dart';
import 'package:business/redux/views/actions/back_view_page_action.dart';
import 'package:business/redux/views/actions/go_view_crumb_action.dart';
import 'package:business/redux/views/actions/open_view_page_action.dart';
import 'package:business/redux/views/actions/run_view_action.dart';
import 'package:material_ui/material_ui.dart';
import 'package:ui/views/view_preview.dart';
import 'package:ui/views/view_stage.dart';
import 'package:ui/views/view_surface.dart';

import '../common/every.dart';
import '../common/trend.dart';
import '../mappers/views_mappers.dart';

/// A kept project in its own preview window (docs/studio.md §7.9): the
/// project's frame and menu around its page, and nothing of Studio.
class ViewPreviewConnector extends StatelessWidget {
  const ViewPreviewConnector({super.key});

  @override
  Widget build(BuildContext context) => StoreConnector<AppState, _Vm>(
    debug: this,
    vm: () => _Factory(this),
    builder: (context, vm) => Every(
      period: const Duration(seconds: 10),
      onTick: vm.onTick,
      child: ViewPreview(
        stage: vm.stage,
        onAction: vm.onAction,
        onItem: vm.onItem,
        onCrumb: vm.onCrumb,
        onPageBack: vm.onPageBack,
      ),
    ),
  );
}

/// Factory that creates a view-model for the StoreConnector.
class _Factory extends VmFactory<AppState, ViewPreviewConnector, _Vm>
    with Selectors {
  _Factory(super._connector);

  @override
  _Vm fromStore() => _Vm(
    stage: viewStageOf(views, now: clock.now, format: trendFormat()),
    onAction: (a) => dispatch(RunViewAction(a.name, a.context)),
    onItem: (link) => dispatchSync(OpenViewPageAction.menu(link)),
    onCrumb: (i) => dispatchSync(GoViewCrumbAction(i)),
    onPageBack: views.stack.length > 1
        ? () => dispatchSync(BackViewPageAction())
        : null,
    onTick: () => dispatchSync(TickClockAction()),
  );
}

/// The view-model holds the part of the Store state the dumb-widget needs.
class _Vm extends Vm {
  _Vm({
    required this.stage,
    required this.onAction,
    required this.onItem,
    required this.onCrumb,
    required this.onPageBack,
    required this.onTick,
  }) : super(
         equals: [stage, onPageBack != null],
       );

  final ViewStageVm stage;
  final ValueChanged<ViewActionVm> onAction;
  final ValueChanged<String> onItem;
  final ValueChanged<int> onCrumb;
  final VoidCallback? onPageBack;
  final VoidCallback onTick;
}
