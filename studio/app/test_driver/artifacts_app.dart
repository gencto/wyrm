// The real Studio entrypoint with a driver extension, for the live test of
// the HTML pages in views (test_driver/artifacts_app_test.dart): it opens
// test_driver/artifact_canary.html in the views lab and in a preview
// window, both as the shipped app does. In either engine a write the page
// asks for is agreed to after a moment, as a person would.
import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'package:app/common/preview_windows.dart';
import 'package:app/navigation/app_router.dart';
import 'package:app/navigation/enter_studio_action.dart';
import 'package:app/navigation/go_action.dart';
import 'package:app/preview_app.dart';
import 'package:app/run_env.dart';
import 'package:async_redux/async_redux.dart';
import 'package:business/dependencies.dart';
import 'package:business/environment.dart';
import 'package:business/redux/app_state.dart';
import 'package:business/redux/login/actions/log_in_action.dart';
import 'package:business/redux/login/actions/set_gateway_action.dart';
import 'package:business/redux/login/actions/set_password_action.dart';
import 'package:business/redux/login/actions/set_user_action.dart';
import 'package:business/redux/views/actions/edit_view_project_action.dart';
import 'package:business/redux/views/actions/set_view_project_meta_action.dart';
import 'package:business/wyrm/artifacts/artifact_page.dart';
import 'package:flutter/services.dart';
import 'package:flutter_driver/driver_extension.dart';
import 'package:material_ui/material_ui.dart';
import 'package:models/view_project_meta.dart';
import 'package:storage/storage.dart';
import 'package:ui/overlays/confirm_dialog.dart';
import 'package:webview_flutter/webview_flutter.dart';
import 'package:wyrm_client/wyrm_client.dart';

const _id = 'artifact-canary';
const _root = 'wy/canary/storage/canary';

late Store<AppState> _store;

AppDependencies get _deps => _store.dependencies! as AppDependencies;

/// The web view of the control step, kept so that it runs on: nothing
/// guards it.
final _control = WebViewController();
final _controlView = OverlayEntry(
  builder: (_) => Center(
    child: SizedBox.square(
      dimension: 400,
      child: WebViewWidget(controller: _control),
    ),
  ),
);

Future<void> main(List<String> args) async {
  if (args case [multiWindowArgument, _, final project, ...]) {
    WidgetsFlutterBinding.ensureInitialized();
    _drawCovered();
    _agree();
    return runPreview(await Environment.dev(), project);
  }
  enableFlutterDriverExtension(handler: _step);
  _drawCovered();
  _agree();
  await runEnv(
    await Environment.dev(),
    onStore: (s) => _store = s,
    settings: (await Directory.systemTemp.createTemp('wyrm-artifacts')).path,
  );
}

/// Goes on drawing under other windows and on another desktop: a hidden
/// Flutter window stands still, and a person may be working on this computer.
void _drawCovered() =>
    SystemChannels.lifecycle.setMessageHandler((_) async => null);

/// Agrees to every confirmation, two seconds after it is seen, once: a
/// dialog that is closing is still in the tree.
void _agree() {
  var seen = 0;
  Route<Object?>? agreed;
  Timer.periodic(const Duration(seconds: 1), (_) {
    Element? dialog;
    void look(Element e) {
      if (e.widget is ConfirmDialog) {
        dialog = ModalRoute.of(e) == agreed ? null : e;
      } else {
        e.visitChildren(look);
      }
    }

    WidgetsBinding.instance.rootElement?.visitChildren(look);
    seen = dialog == null ? 0 : seen + 1;
    if (dialog case final d? when seen > 2) {
      agreed = ModalRoute.of(d);
      Navigator.of(d).pop(true);
    }
  });
}

Future<String> _step(String? step) async {
  final [name, ...rest] = (step ?? '').split('\n');
  final api = _deps.session?.api;
  switch (name) {
    case 'login':
      _store
        ..dispatchSync(SetGatewayAction(rest[0]))
        ..dispatchSync(SetUserAction('admin'))
        ..dispatchSync(SetPasswordAction('wyrm-demo-1'));
      await _store.dispatchAndWait(EnterStudioAction(LogInAction()));
      return 'token ${_store.state.session.token != null}';
    case 'publish':
      await api!
          .invoke(
            'wy/canary/storage',
            'publish',
            Value.from({'path': 'canary/${rest[0]}', 'value': rest[1]}),
          )
          .drain<void>();
      return 'published';
    case 'read':
      final e = await api!
          .subscribe('$_root/${rest[0]}')
          .firstWhere((e) => e is ValSample)
          .timeout(const Duration(seconds: 5));
      return switch ((e as ValSample).sample.v) {
        VStr(:final v) => v,
        final v => '$v',
      };
    case 'keep':
      final page = rest.join('\n');
      await _deps.viewProjects.save(
        StoredProject(
          id: _id,
          title: 'Canary',
          manifest: '$_id.project.json',
          docs: {
            'canary.html': page,
            '$_id.project.json': jsonEncode({
              'wyrm_views': 1,
              'id': _id,
              'title': 'Canary',
              'home': 'home',
              'pages': [
                {
                  'id': 'home',
                  'title': 'Canary',
                  'kind': 'html',
                  'file': 'canary.html',
                  'reads': ['$_root/**'],
                  'writes': ['$_root/**'],
                  'allowWrites': artifactHash(page),
                },
              ],
              'nav': [
                {'page': 'home'},
              ],
            }),
          },
        ),
        nowUs: 1,
      );
      await _store.dispatchAndWait(
        SetViewProjectMetaAction(
          _id,
          const ViewProjectMeta(title: 'Canary', writes: true),
        ),
      );
      return 'kept';
    case 'lab':
      await _store.dispatchAndWait(EditViewProjectAction(_id));
      _store.dispatchSync(GoAction.push(const ViewsLabRoute()));
      return 'lab';
    case 'problems':
      return _store.state.problems.items.join('\n');
    case 'leave':
      _store.dispatchSync(GoAction.pop());
      for (var i = 0; i < 50 && _deps.artifactBridge.open > 0; i++) {
        await Future<void>.delayed(const Duration(milliseconds: 100));
      }
      return 'left ${_deps.artifactBridge.open}';
    case 'preview':
      await PreviewWindows.running!.open(_id, 'Canary');
      return 'opened';
    case 'close':
      PreviewWindows.running!.closeAll();
      return 'closed';
    case 'control':
      await _control.setJavaScriptMode(JavaScriptMode.unrestricted);
      // In the window: WebKit lets a page nobody sees stand still.
      appRouter.navigatorKey.currentState!.overlay!.insert(_controlView);
      await _control.loadHtmlString(rest.join('\n'));
      return 'control';
    case 'uncontrol':
      await _control.loadHtmlString('<!doctype html>');
      _controlView.remove();
      return 'gone';
  }
  return 'unknown $name';
}
