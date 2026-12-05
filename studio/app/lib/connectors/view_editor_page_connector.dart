import 'package:async_redux/async_redux.dart';
import 'package:auto_route/auto_route.dart';
import 'package:business/redux/app_state.dart';
import 'package:business/redux/view_editor/actions/close_view_editor_action.dart';
import 'package:business/redux/view_editor/actions/edit_view_draft_action.dart';
import 'package:business/redux/view_editor/actions/open_view_editor_action.dart';
import 'package:business/redux/view_editor/actions/select_view_menu_item_action.dart';
import 'package:business/redux/view_editor/actions/select_view_part_action.dart';
import 'package:business/redux/view_editor/actions/set_view_editor_page_action.dart';
import 'package:business/redux/view_editor/actions/set_view_editor_width_action.dart';
import 'package:business/redux/view_editor/actions/undo_view_edit_action.dart';
import 'package:business/redux/views/actions/publish_view_project_action.dart';
import 'package:business/wyrm/decode/view_props.dart';
import 'package:business/wyrm/views/view_editor.dart';
import 'package:material_ui/material_ui.dart';
import 'package:ui/pages/view_editor_page.dart';
import 'package:ui/shell/window_bar.dart';

import '../common/trend.dart';
import '../common/window.dart';
import '../dialogs/views_dialogs.dart';
import '../mappers/view_editor_mappers.dart';
import '../navigation/go_action.dart';
import '../navigation/view_project_actions.dart';

/// The views builder on the draft of the kept project [id].
@RoutePage()
class ViewEditorPageConnector extends StatelessWidget {
  const ViewEditorPageConnector({required this.id, super.key});

  final String id;

  @override
  Widget build(BuildContext context) => StoreConnector<AppState, _Vm>(
    debug: this,
    vm: () => _Factory(this),
    onInit: (store) => store.dispatch(OpenViewEditorAction(id)),
    onDispose: (store) => store.dispatchSync(CloseViewEditorAction()),
    builder: (context, vm) => ViewEditorPage(
      vm: vm.page,
      window: vm.window,
      onBack: () => vm.onBar(GoAction.pop()),
      onPage: vm.onPage,
      onAddPage: () => addViewPage(context),
      onWidth: vm.onWidth,
      onUndo: () => vm.onUndo(false),
      onRedo: () => vm.onUndo(true),
      onPreview: () => vm.onBar(RunViewInStudioAction(id)),
      onPublish: () => vm.onBar(PublishViewProjectAction(id)),
      onAdd: (type) => vm.onEdit(ViewEditAdd(type)),
      onPick: vm.onPick,
      onCell: (n) => vm.onEdit(ViewEditCell(columns: n)),
      onRows: (n) => vm.onEdit(ViewEditCell(rows: n)),
      onMove: (by) => vm.onEdit(ViewEditMove(by)),
      onRemove: () => vm.onEdit(const ViewEditRemove()),
      onProp: (name, text) =>
          vm.onEdit(ViewEditProp(name, propValueOf(name, text))),
      onMenuPick: vm.onMenuPick,
      onMenu: (act) => vm.onEdit(act.edit),
      onAddGroup: () => addViewMenuGroup(context),
      onBind: (name) => bindViewProp(context, name),
      onActKind: (k) => vm.onEdit(ViewEditActionKind(k.domain)),
      onActField: (f, t) => vm.onEdit(ViewEditActionField(f.domain, t)),
    ),
  );
}

class _Factory extends VmFactory<AppState, ViewEditorPageConnector, _Vm>
    with Selectors {
  _Factory(super._connector);

  @override
  _Vm fromStore() => _Vm(
    page: viewEditorVmOf(this, format: trendFormat()),
    window: windowBar(fullScreen: window.fullScreen),
    onPage: (id) => dispatchSync(SetViewEditorPageAction(id)),
    onWidth: (w) => dispatchSync(SetViewEditorWidthAction(w.domain)),
    onUndo: (redo) => dispatch(UndoViewEditAction(redo: redo)),
    onBar: dispatch,
    onPick: (id) => dispatchSync(SelectViewPartAction(id)),
    onMenuPick: (path) => dispatchSync(SelectViewMenuItemAction(path)),
    onEdit: (edit) => dispatch(EditViewDraftAction(edit)),
  );
}

class _Vm extends Vm {
  _Vm({
    required this.page,
    required this.window,
    required this.onPage,
    required this.onWidth,
    required this.onUndo,
    required this.onBar,
    required this.onPick,
    required this.onMenuPick,
    required this.onEdit,
  }) : super(equals: [page, window]);

  final ViewEditorVm page;
  final WindowBarVm window;
  final ValueChanged<String> onPage;
  final ValueChanged<EditorWidth> onWidth;
  final ValueChanged<bool> onUndo;
  final ValueChanged<ReduxAction<AppState>> onBar;
  final ValueChanged<String> onPick;
  final ValueChanged<String> onMenuPick;
  final ValueChanged<ViewEdit> onEdit;
}
