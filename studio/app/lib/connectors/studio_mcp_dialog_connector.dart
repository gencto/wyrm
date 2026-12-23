import 'package:async_redux/async_redux.dart';
import 'package:business/redux/app_state.dart';
import 'package:business/redux/clock/actions/tick_clock_action.dart';
import 'package:business/redux/studio_mcp/actions/remove_mcp_client_action.dart';
import 'package:business/redux/studio_mcp/actions/set_mcp_client_sees_action.dart';
import 'package:business/redux/studio_mcp/actions/set_studio_mcp_enabled_action.dart';
import 'package:business/redux/system/actions/copy_text_action.dart';
import 'package:material_ui/material_ui.dart';
import 'package:models/system_notice.dart';
import 'package:ui/system/studio_mcp_dialog.dart';

import '../common/every.dart';
import '../dialogs/studio_mcp_dialogs.dart';
import '../mappers/studio_mcp_mappers.dart';

/// *Studio for Claude* of System (ADR 0079), opened by `showStudioMcp`.
class StudioMcpDialogConnector extends StatelessWidget {
  const StudioMcpDialogConnector({super.key});

  @override
  Widget build(BuildContext context) => StoreConnector<AppState, _Vm>(
    debug: this,
    vm: () => _Factory(this),
    builder: (context, vm) => Every(
      period: const Duration(seconds: 10),
      onTick: vm.onTick,
      child: StudioMcpDialog(
        vm: vm.dialog,
        onOn: vm.onOn,
        onAdd: (name) => addMcpClient(context, name),
        onRemove: vm.onRemove,
        onToggleSees: vm.onToggleSees,
        onCopy: vm.onCopy,
      ),
    ),
  );
}

/// Factory that creates a view-model for the StoreConnector.
class _Factory extends VmFactory<AppState, StudioMcpDialogConnector, _Vm>
    with Selectors {
  _Factory(super._connector);

  @override
  _Vm fromStore() => _Vm(
    dialog: studioMcpVmOf(this),
    onTick: () => dispatchSync(TickClockAction()),
    onOn: (on) => dispatch(SetStudioMcpEnabledAction(on: on)),
    onRemove: (id) => dispatch(RemoveMcpClientAction(id)),
    // the other way than it was drawn
    onToggleSees: (id) => dispatch(
      SetMcpClientSeesAction(
        id,
        on: studioMcp.clients.any((c) => c.id == id && !c.maySee),
      ),
    ),
    onCopy: (text) =>
        dispatch(CopyTextAction(text, const SystemNotice.commandCopied())),
  );
}

/// The view-model holds the part of the Store state the dumb-widget needs.
class _Vm extends Vm {
  _Vm({
    required this.dialog,
    required this.onTick,
    required this.onOn,
    required this.onRemove,
    required this.onToggleSees,
    required this.onCopy,
  }) : super(equals: [dialog]);

  final StudioMcpVm dialog;
  final VoidCallback onTick;
  final ValueChanged<bool> onOn;
  final ValueChanged<String> onRemove;
  final ValueChanged<String> onToggleSees;
  final ValueChanged<String> onCopy;
}
