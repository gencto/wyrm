// The real Studio for a real MCP client (ADR 0079), on settings of its own
// in a temporary directory, logged in to a gateway_dev, with one project
// and one client that may see pages:
//
//   cargo run -p wyrm-gateway --example gateway_dev      # PORT=<n>
//   cd studio/app && flutter run -d macos \
//     --target=test_driver/studio_mcp_app.dart \
//     --dart-define=WYRM_GATEWAY=http://127.0.0.1:<n>
//
// It prints `STUDIO MCP <address> <token>`; the token is good for this run
// alone. Then, with a configuration of its own for the client:
//
//   claude -p "…" --strict-mcp-config --mcp-config <file>
//
// studio_mcp_app_test.dart drives it as such a client.
import 'dart:async';
import 'dart:io';

import 'package:app/preview_app.dart';
import 'package:app/run_env.dart';
import 'package:async_redux/async_redux.dart';
import 'package:business/environment.dart';
import 'package:business/redux/app_state.dart';
import 'package:business/redux/login/actions/log_in_action.dart';
import 'package:business/redux/login/actions/set_gateway_action.dart';
import 'package:business/redux/login/actions/set_password_action.dart';
import 'package:business/redux/login/actions/set_user_action.dart';
import 'package:business/redux/studio_mcp/actions/add_mcp_client_action.dart';
import 'package:business/redux/studio_mcp/actions/set_mcp_client_sees_action.dart';
import 'package:business/redux/studio_mcp/actions/set_studio_mcp_enabled_action.dart';
import 'package:business/redux/views/actions/open_views_lab_action.dart';
import 'package:business/redux/views/actions/save_view_project_action.dart';
import 'package:business/redux/views/actions/set_view_project_action.dart';
import 'package:business/wyrm/mcp/studio_mcp.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';
import 'package:flutter_driver/driver_extension.dart';
import 'package:ui/views/catalog/wyrm_catalog.dart';

// ignore: do_not_use_environment, a parameter of the run.
const _gateway = String.fromEnvironment('WYRM_GATEWAY');

Future<void> main(List<String> args) async {
  if (args case [multiWindowArgument, _, final project, ...]) {
    return runPreview(await Environment.dev(), project);
  }
  final ready = Completer<String>();
  enableFlutterDriverExtension(handler: (_) => ready.future);
  // goes on drawing under other windows: a person may be working here
  SystemChannels.lifecycle.setMessageHandler((_) async => null);
  late final Store<AppState> store;
  final own = await Directory.systemTemp.createTemp('studio-mcp');
  await runEnv(
    await Environment.dev(),
    settings: own.path,
    onStore: (s) => store = s,
  );
  store
    ..dispatchSync(SetGatewayAction(_gateway))
    ..dispatchSync(SetUserAction('admin'))
    ..dispatchSync(SetPasswordAction('admin password'));
  await store.dispatchAndWait(LogInAction());
  await store.dispatchAndWait(
    OpenViewsLabAction(catalog: wyrmCatalogSchemas()),
  );
  store.dispatchSync(SetViewProjectAction(on: true));
  await store.dispatchAndWait(SaveViewProjectAction());
  await store.dispatchAndWait(SetStudioMcpEnabledAction(on: true));
  final add = AddMcpClientAction('Live');
  await store.dispatchAndWait(add);
  final client = store.state.studioMcp.clients.single;
  await store.dispatchAndWait(SetMcpClientSeesAction(client.id, on: true));
  final at = StudioMcp.addressOf(store.state.studioMcp.port!);
  ready.complete('$at ${add.token}');
  debugPrint(
    'STUDIO MCP $at ${add.token} '
    'logged in: ${store.state.session.token != null}',
  );
}
