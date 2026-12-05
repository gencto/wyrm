import 'package:async_redux/async_redux.dart';
import 'package:auto_route/auto_route.dart';
import 'package:business/redux/app_state.dart';
import 'package:business/redux/views/actions/set_selected_view_project_action.dart';
import 'package:business/redux/views/actions/set_view_projects_filter_action.dart';
import 'package:material_ui/material_ui.dart';
import 'package:ui/pages/views_page.dart';

import '../dialogs/views_dialogs.dart';
import '../mappers/view_project_mappers.dart';

/// Views (docs/design/specs/views-builder.md): the projects Studio keeps,
/// mapped by `view_project_mappers.dart`; what asks first is in
/// `views_dialogs.dart`. One action per intent.
@RoutePage()
class ViewsPageConnector extends StatelessWidget {
  const ViewsPageConnector({super.key});

  @override
  Widget build(BuildContext context) => StoreConnector<AppState, _Vm>(
    debug: this,
    vm: () => _Factory(this),
    builder: (context, vm) => ViewsPage(
      vm: vm.page,
      onNew: () => newView(context),
      onFilter: vm.onFilter,
      onRow: vm.onRow,
      onAction: (a) => runViewsAction(context, a),
    ),
  );
}

class _Factory extends VmFactory<AppState, ViewsPageConnector, _Vm>
    with Selectors {
  _Factory(super._connector);

  @override
  _Vm fromStore() => _Vm(
    page: viewsVmOf(this),
    onFilter: (f) => dispatchSync(SetViewProjectsFilterAction(f.domain)),
    onRow: (id) => dispatchSync(SetSelectedViewProjectAction(id)),
  );
}

class _Vm extends Vm {
  _Vm({
    required this.page,
    required this.onFilter,
    required this.onRow,
  }) : super(equals: [page]);

  final ViewsVm page;
  final ValueChanged<ViewsFilterTab> onFilter;
  final ValueChanged<String> onRow;
}
