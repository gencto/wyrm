import 'package:async_redux/async_redux.dart';
import 'package:business/redux/app_state.dart';
import 'package:business/redux/studio_mcp/actions/add_mcp_client_action.dart';
import 'package:material_ui/material_ui.dart';

import '../connectors/studio_mcp_dialog_connector.dart';

/// Opens *Studio for Claude* over [context] (System).
Future<void> showStudioMcp(BuildContext context) => showDialog<void>(
  context: context,
  builder: (_) => const StudioMcpDialogConnector(),
);

/// Adds a client called [name]; its token goes from the action to the
/// dialog, past the store. Null: it was not made.
Future<String?> addMcpClient(BuildContext context, String name) async {
  final add = AddMcpClientAction(name);
  await StoreProvider.dispatchAndWait<AppState>(context, add);
  return add.token;
}
