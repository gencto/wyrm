import 'package:async_redux/async_redux.dart';
import 'package:auto_route/auto_route.dart';
import 'package:business/redux/app_state.dart';
import 'package:business/redux/clock/actions/tick_clock_action.dart';
import 'package:business/redux/views/actions/back_view_page_action.dart';
import 'package:business/redux/views/actions/close_view_run_action.dart';
import 'package:business/redux/views/actions/go_view_crumb_action.dart';
import 'package:business/redux/views/actions/open_view_page_action.dart';
import 'package:business/redux/views/actions/run_view_action.dart';
import 'package:material_ui/material_ui.dart';
import 'package:ui/shell/window_bar.dart';
import 'package:ui/views/view_preview.dart';
import 'package:ui/views/view_stage.dart';
import 'package:ui/views/view_surface.dart';

import '../common/every.dart';
import '../common/trend.dart';
import '../common/window.dart';
import '../mappers/view_project_mappers.dart';
import '../mappers/views_mappers.dart';
import '../navigation/go_action.dart';
import '../navigation/view_project_actions.dart';

/// A kept project running inside Studio (board *Open in Studio*,
/// docs/design/specs/views-builder.md): the preview's renderer under
/// Studio's bar. Leaving the page closes what the project subscribed.
@RoutePage()
class ViewRunPageConnector extends StatelessWidget {
  const ViewRunPageConnector({super.key});

  @override
  Widget build(BuildContext context) => StoreConnector<AppState, _Vm>(
    debug: this,
    vm: () => _Factory(this),
    onDispose: (store) => store.dispatchSync(CloseViewRunAction()),
    builder: (context, vm) => Every(
      period: const Duration(seconds: 10),
      onTick: vm.onTick,
      child: ViewPreview(
        stage: vm.stage,
        window: vm.window,
        bar: vm.bar,
        onAction: vm.onAction,
        onItem: vm.onItem,
        onCrumb: vm.onCrumb,
        onPageBack: vm.onPageBack,
        onBack: vm.onBack,
        onFullScreen: vm.onFullScreen,
        onEdit: vm.onEdit,
      ),
    ),
  );
}

class _Factory extends VmFactory<AppState, ViewRunPageConnector, _Vm>
    with Selectors {
  _Factory(super._connector);

  @override
  _Vm fromStore() => _Vm(
    stage: viewStageOf(this, format: trendFormat()),
    window: windowBar(fullScreen: window.fullScreen),
    bar: viewRunBarOf(this),
    onAction: (a) => dispatch(RunViewAction(a.name, a.context)),
    onItem: (link) => dispatchSync(OpenViewPageAction.menu(link)),
    onCrumb: (i) => dispatchSync(GoViewCrumbAction(i)),
    onPageBack: views.stack.length > 1
        ? () => dispatchSync(BackViewPageAction())
        : null,
    onTick: () => dispatchSync(TickClockAction()),
    onBack: () => dispatch(GoAction.pop()),
    // The project is read when the action runs, not kept from here.
    onFullScreen: () => dispatch(RunViewBarAction(.fullScreen)),
    onEdit: () => dispatch(RunViewBarAction(.edit)),
  );
}

class _Vm extends Vm {
  _Vm({
    required this.stage,
    required this.window,
    required this.bar,
    required this.onAction,
    required this.onItem,
    required this.onCrumb,
    required this.onPageBack,
    required this.onTick,
    required this.onBack,
    required this.onFullScreen,
    required this.onEdit,
  }) : super(equals: [stage, window, bar, onPageBack != null]);

  final ViewStageVm stage;
  final WindowBarVm window;
  final ViewRunBarVm? bar;
  final ValueChanged<ViewActionVm> onAction;
  final ValueChanged<String> onItem;
  final ValueChanged<int> onCrumb;
  final VoidCallback? onPageBack;
  final VoidCallback onTick;
  final VoidCallback onBack;
  final VoidCallback onFullScreen;
  final VoidCallback onEdit;
}
