import 'package:async_redux/async_redux.dart';
import 'package:business/redux/app_state.dart';
import 'package:business/redux/views/actions/remove_viewer_server_action.dart';
import 'package:business/redux/views/actions/retrieve_viewer_server_action.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';
import 'package:ui/overlays/confirm_dialog.dart';

import '../connectors/viewer_server_dialog_connector.dart';

/// Opens *Viewer server…* over [context] (Views, *In a browser*) with the
/// record as the gateway has it now.
Future<void> showViewerServer(BuildContext context) async {
  final read = StoreProvider.dispatchAndWait<AppState>(
    context,
    RetrieveViewerServerAction(),
  );
  await showDialog<void>(
    context: context,
    builder: (dialog) => ViewerServerDialogConnector(
      onRemove: () => removeViewerServer(dialog),
    ),
  );
  await read;
}

/// Asks, then removes this computer's record from the gateway.
Future<void> removeViewerServer(BuildContext context) async {
  final sure = await ConfirmDialog.ask(
    context,
    title: S.current.viewerServerRemoveTitle,
    message: S.current.viewerServerRemoveMessage,
    confirm: S.current.remove,
    cancel: S.current.cancel,
  );
  if (sure && context.mounted) {
    await StoreProvider.dispatchAndWait<AppState>(
      context,
      RemoveViewerServerAction(),
    );
  }
}
