// The real Studio entrypoint with a driver extension, for the live test of
// the preview windows (test_driver/preview_app_test.dart): unlike
// `flutter test integration_test/…`, a preview window's engine starts on
// this `main` with its arguments, as it does in the shipped app
// (lib/main.dart). The driver asks for whole steps by name; each runs here
// with the app's own store and answers a line of what it found.
import 'package:app/common/preview_windows.dart';
import 'package:app/preview_app.dart';
import 'package:app/run_env.dart';
import 'package:async_redux/async_redux.dart';
import 'package:business/environment.dart';
import 'package:business/redux/app_state.dart';
import 'package:business/redux/login/actions/log_in_action.dart';
import 'package:business/redux/login/actions/set_gateway_action.dart';
import 'package:business/redux/login/actions/set_password_action.dart';
import 'package:business/redux/login/actions/set_user_action.dart';
import 'package:business/redux/views/actions/open_views_lab_action.dart';
import 'package:business/redux/views/actions/save_view_project_action.dart';
import 'package:business/redux/views/actions/set_view_project_action.dart';
import 'package:business/redux/views/actions/set_view_source_action.dart';
import 'package:flutter_driver/driver_extension.dart';
import 'package:ui/views/catalog/wyrm_catalog.dart';
import 'package:window_manager/window_manager.dart';

const _overview = 'demo-plant.a2ui.jsonl';

late Store<AppState> _store;

Future<void> main(List<String> args) async {
  if (args case [multiWindowArgument, _, final project, ...]) {
    return runPreview(await Environment.dev(), project);
  }
  enableFlutterDriverExtension(handler: _step);
  await runEnv(await Environment.dev(), onStore: (s) => _store = s);
}

Future<String> _step(String? step) async {
  final [name, ...rest] = (step ?? '').split(' ');
  switch (name) {
    case 'login':
      _store
        ..dispatchSync(SetGatewayAction(rest[0]))
        ..dispatchSync(SetUserAction('admin'))
        ..dispatchSync(SetPasswordAction('wyrm-demo-1'));
      await _store.dispatchAndWait(LogInAction());
      return 'token ${_store.state.session.token != null}';
    case 'keep':
      await _store.dispatchAndWait(
        OpenViewsLabAction(catalog: wyrmCatalogSchemas()),
      );
      _store.dispatchSync(SetViewProjectAction(on: true));
      await _store.dispatchAndWait(SaveViewProjectAction());
      final p = _store.state.views.projects;
      return 'kept ${p.map((e) => e.id).join(',')}';
    case 'open':
      final p = _store.state.views.projects.first;
      await PreviewWindows.running!.open(p.id, p.title);
      return 'opened ${p.id}';
    case 'edit':
      final doc = _store.state.views.docs[_overview]!;
      _store.dispatchSync(
        SetViewSourceAction(
          '${doc.trimRight()}\n'
          '{"version": "v0.9.1", "updateComponents": {"surfaceId": '
          '"demo-plant", "components": [{"id": "root", "component": '
          '"Column", "children": ["note"]}, {"id": "note", "component": '
          '"Text", "text": "Edited in the lab"}]}}\n',
        ),
      );
      return 'edited';
    case 'tray':
      final names = SelectViews(_store.state).firstProjects;
      return 'tray ${names.map((p) => p.id).join(',')}';
    case 'focus':
      final p = _store.state.views.projects.first;
      await PreviewWindows.running!.keepInFocus(p.id, on: rest[0] == 'on');
      return 'focus ${rest[0]}';
    case 'state':
      final p = _store.state.views.projects.first;
      final w = PreviewWindows.running!.windowOf(p.id);
      final key = WindowManager.instance
          .getAll()
          .where((w) => w.isFocused)
          .map((w) => w.title)
          .join(',');
      return 'key=${w?.isFocused} top=${w?.isAlwaysOnTop} keyWindow=$key';
    case 'close':
      PreviewWindows.running!.closeAll();
      return 'closed';
  }
  return 'unknown $name';
}
