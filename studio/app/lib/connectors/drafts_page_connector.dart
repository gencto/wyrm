import 'package:async_redux/async_redux.dart';
import 'package:auto_route/auto_route.dart';
import 'package:business/redux/app_state.dart';
import 'package:business/redux/clock/actions/tick_clock_action.dart';
import 'package:business/redux/drafts/actions/accept_draft_action.dart';
import 'package:business/redux/drafts/actions/close_drafts_action.dart';
import 'package:business/redux/drafts/actions/select_draft_action.dart';
import 'package:business/redux/drafts/actions/show_draft_change_action.dart';
import 'package:business/redux/drafts/actions/undo_draft_action.dart';
import 'package:business/wyrm/flow_view/flow_view.dart' show newFlowId;
import 'package:material_ui/material_ui.dart';
import 'package:ui/drafts/draft_change_view.dart' show DraftSideTab;
import 'package:ui/models/trusted_draft.dart';
import 'package:ui/pages/drafts_page.dart';
import 'package:ui/shell/window_bar.dart';

import '../common/every.dart';
import '../common/trend.dart';
import '../common/window.dart';
import '../dialogs/draft_dialogs.dart';
import '../mappers/draft_mappers.dart';
import '../navigation/app_router.dart';
import '../navigation/go_action.dart';

/// The inbox of drafts (ADR 0058, amendment 2), mapped by
/// `draft_mappers.dart`. Leaving the page closes what a preview reads.
@RoutePage()
class DraftsPageConnector extends StatelessWidget {
  const DraftsPageConnector({super.key});

  @override
  Widget build(BuildContext context) => StoreConnector<AppState, _Vm>(
    debug: this,
    vm: () => _Factory(this),
    onInit: (store) => store.dispatch(SelectDraftAction()),
    onDispose: (store) => store.dispatchSync(CloseDraftsAction()),
    builder: (context, vm) => Every(
      period: const Duration(seconds: 10),
      onTick: vm.onTick,
      child: DraftsPage(
        vm: vm.page,
        window: vm.window,
        onBack: vm.onBack,
        onRow: vm.onRow,
        onChange: vm.onChange,
        onSide: vm.onSide,
        onAccept: (id) => acceptDraft(context, id, vm.onAccept),
        onReplace: (id) => acceptDraft(context, id, vm.onAccept, replace: true),
        onDecline: (id) => declineDraft(context, id),
        onUndo: vm.onUndo,
      ),
    ),
  );
}

class _Factory extends VmFactory<AppState, DraftsPageConnector, _Vm>
    with Selectors {
  _Factory(super._connector);

  @override
  _Vm fromStore() => _Vm(
    page: draftsVmOf(this, format: trendFormat()),
    window: windowBar(fullScreen: window.fullScreen),
    onTick: () => dispatchSync(TickClockAction()),
    onBack: () => dispatch(GoAction.pop()),
    onRow: (id) => dispatch(SelectDraftAction(id)),
    onChange: (i) => dispatchSync(ShowDraftChangeAction(change: i)),
    onSide: (side) => dispatchSync(
      ShowDraftChangeAction(
        side: switch (side) {
          DraftSideTab.now => .now,
          DraftSideTab.proposed => .proposed,
        },
      ),
    ),
    onAccept: (d) => dispatch(
      AcceptDraftAction.by(d.id, d.trusted, d.replace, openedFlow: _toFlow),
    ),
    onUndo: (id) => dispatch(UndoDraftAction(id)),
  );

  /// The editor of the flow a draft was opened in.
  static GoAction Function() _toFlow(String? id) =>
      () => GoAction.push(FlowEditorRoute(id: id ?? newFlowId));
}

class _Vm extends Vm {
  _Vm({
    required this.page,
    required this.window,
    required this.onTick,
    required this.onBack,
    required this.onRow,
    required this.onChange,
    required this.onSide,
    required this.onAccept,
    required this.onUndo,
  }) : super(equals: [page, window]);

  final DraftsVm page;
  final WindowBarVm window;
  final VoidCallback onTick;
  final VoidCallback onBack;
  final ValueChanged<String> onRow;
  final ValueChanged<int> onChange;
  final ValueChanged<DraftSideTab> onSide;
  final ValueChanged<TrustedDraft> onAccept;
  final ValueChanged<String> onUndo;
}
