import 'package:async_redux/async_redux.dart';
import 'package:auto_route/auto_route.dart';
import 'package:business/redux/app_state.dart';
import 'package:business/redux/flows/actions/follow_flows_action.dart';
import 'package:business/redux/flows/actions/set_selected_flow_action.dart';
import 'package:business/wyrm/flow_view/flow_view.dart' show newFlowId;
import 'package:material_ui/material_ui.dart';
import 'package:models/workspace.dart';
import 'package:ui/pages/flows_page.dart';
import 'package:wyrm_client/wyrm_client.dart' show Perm;

import '../common/tab_visibility.dart';
import '../mappers/flow_mappers.dart';
import '../mappers/rights_mappers.dart';
import '../navigation/app_router.dart';
import '../navigation/go_action.dart';
import 'flow_run_clock_connector.dart';

/// Flows: the site's flows and their runs, live while shown, mapped by
/// `flow_mappers.dart`; `FlowsPage` words them. One action per intent.
@RoutePage()
class FlowsPageConnector extends StatelessWidget {
  const FlowsPageConnector({super.key});

  @override
  Widget build(BuildContext context) => StoreConnector<AppState, _Vm>(
    debug: this,
    vm: () => _Factory(this),
    builder: (context, vm) => TabVisibility(
      onShow: vm.onShow,
      onHide: vm.onHide,
      child: FlowRunClockConnector(
        child: FlowsPage(
          vm: vm.page,
          onNew: () => vm.onEdit(newFlowId),
          onRow: vm.onRow,
          onEdit: vm.onEdit,
          onDrafts: vm.onDrafts,
        ),
      ),
    ),
  );
}

class _Factory extends VmFactory<AppState, FlowsPageConnector, _Vm>
    with Selectors {
  _Factory(super._connector);

  @override
  _Vm fromStore() {
    final root = site.root ?? '';
    final picked = flows.picked;
    final key = '$root/dataflows/${picked?.id}';
    return _Vm(
      page: FlowsVm(
        site: site.viewed ?? '',
        flows: [for (final f in flows.shown) f.row(flows.runOf(f.id))],
        picked: picked?.id,
        pickedKey: key,
        newDisabled: site.lacks(Perm.config, '$root/dataflows')?.disabled,
        editDisabled: picked == null
            ? null
            : site.lacks(Perm.read, key)?.disabled,
        drafts: drafts.waitingAt[Workspace.flows] ?? 0,
      ),
      onShow: () => dispatchSync(FollowFlowsAction(show: true)),
      onHide: () => dispatchSync(FollowFlowsAction(show: false)),
      onRow: (id) => dispatchSync(SetSelectedFlowAction(id)),
      onDrafts: () => dispatch(GoAction.push(const DraftsRoute())),
      onEdit: (id) => dispatch(GoAction.push(FlowEditorRoute(id: id))),
    );
  }
}

/// What Flows draws ([page], compared) and what it starts (not).
class _Vm extends Vm {
  _Vm({
    required this.page,
    required this.onShow,
    required this.onHide,
    required this.onRow,
    required this.onDrafts,
    required this.onEdit,
  }) : super(equals: [page]);

  final FlowsVm page;
  final VoidCallback onShow;
  final VoidCallback onHide;
  final ValueChanged<String> onRow;
  final VoidCallback onDrafts;
  final ValueChanged<String> onEdit;
}
