import 'package:async_redux/async_redux.dart';
import 'package:business/redux/app_state.dart';
import 'package:business/redux/views/actions/register_viewer_server_action.dart';
import 'package:business/redux/views/actions/set_viewer_server_enabled_action.dart';
import 'package:material_ui/material_ui.dart';
import 'package:ui/overlays/viewer_server_dialog.dart';

import '../common/save_viewer_ca_action.dart';
import '../mappers/viewer_server_mappers.dart';

/// *Viewer server…* of Views (ADR 0078), opened by `showViewerServer`:
/// what the gateway knows of this computer, and the changes an
/// administrator makes there.
class ViewerServerDialogConnector extends StatelessWidget {
  const ViewerServerDialogConnector({required this.onRemove, super.key});

  /// Asks before it removes the record: the opener's, which holds the
  /// dialog's context.
  final VoidCallback onRemove;

  @override
  Widget build(BuildContext context) => StoreConnector<AppState, _Vm>(
    debug: this,
    vm: () => _Factory(this),
    builder: (context, vm) => ViewerServerDialog(
      vm: vm.dialog,
      onRegister: vm.onRegister,
      onEnabled: vm.onEnabled,
      onRemove: onRemove,
      onSaveCa: vm.onSaveCa,
    ),
  );
}

class _Factory extends VmFactory<AppState, ViewerServerDialogConnector, _Vm>
    with Selectors {
  _Factory(super._connector);

  @override
  _Vm fromStore() => _Vm(
    dialog: viewerServerVmOf(this),
    onRegister: (f) =>
        dispatch(RegisterViewerServerAction(name: f.name, names: f.names)),
    onEnabled: (on) => dispatch(SetViewerServerEnabledAction(enabled: on)),
    onSaveCa: () => dispatch(SaveViewerCaAction()),
  );
}

class _Vm extends Vm {
  _Vm({
    required this.dialog,
    required this.onRegister,
    required this.onEnabled,
    required this.onSaveCa,
  }) : super(equals: [dialog]);

  final ViewerServerDialogVm dialog;
  final ValueChanged<ViewerServerForm> onRegister;
  final ValueChanged<bool> onEnabled;
  final VoidCallback onSaveCa;
}
