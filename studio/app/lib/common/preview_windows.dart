import 'dart:async';

import 'package:async_redux/async_redux.dart';
import 'package:business/dependencies.dart';
import 'package:business/redux/app_state.dart';
import 'package:business/wyrm/decode/preview_handoff.dart';
import 'package:business/wyrm/views/preview_push.dart';
import 'package:desktop_multi_window/desktop_multi_window.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';
import 'package:logging/logging.dart';
import 'package:models/preview_call.dart';
import 'package:models/view_project_content.dart';
import 'package:window_manager/window_manager.dart';

import 'window.dart';

/// The preview windows of the projects Studio keeps (docs/studio.md §7.9),
/// as the main engine holds them: one window per project, each a Flutter
/// engine of its own (`desktop_multi_window`), which asks this engine for
/// its project and session over [previewChannel], is handed its project
/// again when the views lab edits it ([PreviewPush]), and is told to let
/// the session go when its window closes or the session here ends.
final class PreviewWindows {
  PreviewWindows(this._store);

  final Store<AppState> _store;
  final _open = <String, _Preview>{};
  StreamSubscription<bool>? _ended;
  PreviewPush? _push;

  static const _channel = WindowMethodChannel(
    previewChannel,
    mode: ChannelMode.unidirectional,
  );

  static final _log = Logger('studio.preview');

  /// The preview windows of the running Studio, once installed: the tray
  /// opens them; a live test opens them the same way.
  @visibleForTesting
  static PreviewWindows? get running => _running;
  static PreviewWindows? _running;

  AppDependencies get _deps => _store.dependencies! as AppDependencies;

  /// Answers the preview windows, and closes them all when the session
  /// ends (a log-out, an expiry).
  Future<void> install() async {
    _running = this;
    await _channel.setMethodCallHandler(_answer);
    _ended = _store.onChange
        .map((s) => SelectSession(s).isAvailable)
        .distinct()
        .where((available) => !available)
        .listen((_) => closeAll());
    _push = PreviewPush(
      states: _store.onChange,
      now: _store.state,
      send: _hand,
    );
  }

  Future<void> dispose() async {
    if (_running == this) {
      _running = null;
    }
    await _ended?.cancel();
    await _push?.cancel();
    await _channel.setMethodCallHandler(null);
    closeAll();
  }

  /// The one question a preview window asks: its handoff. Null when there
  /// is none to give (no session, no such project): the window says so.
  Future<Object?> _answer(MethodCall call) async {
    final id = previewProjectOf(call.arguments);
    if (PreviewCall.fromWire(call.method) != .handoff || id == null) {
      throw MissingPluginException('preview: ${call.method}');
    }
    final handoff = (await _deps.previewHandoff(id))?.inWindow(
      _open[id]?.window?.id,
    );
    _log.fine('preview $id: handoff ${handoff == null ? 'refused' : 'given'}');
    return handoff?.toWire();
  }

  /// Hands [project], as the views lab holds it now, to its preview window
  /// when one is open (docs/studio.md §7.9). The window keeps the last
  /// good document of what does not read.
  void _hand(ViewProjectContent project) {
    final preview = _open[project.id];
    if (preview == null) {
      return;
    }
    preview.controller
        .invokeMethod<void>(PreviewCall.project.wire, projectWireOf(project))
        .catchError((Object e) {
          // A window whose engine does not answer yet: it is handed the
          // lab's project when it asks for its handoff.
          _log.fine('preview ${project.id}: not handed on: $e');
        })
        .ignore();
  }

  /// Shows the preview window of the project [id] (titled [title]): the
  /// one open already, in front, or a new one.
  Future<void> open(String id, String title) async {
    if (_open[id] case final had?) {
      had.window
        ?..show()
        ..focus();
      return;
    }
    const windows = WindowManager.instance;
    final before = {for (final w in windows.getAll()) w.id};
    final controller = await WindowController.create(
      WindowConfiguration(arguments: id),
    );
    // `desktop_multi_window` names no native window: the one that was not
    // there before is the preview's.
    final window = windows
        .getAll()
        .where((w) => !before.contains(w.id))
        .firstOrNull;
    final preview = _Preview(controller, window);
    _open[id] = preview;
    if (window != null) {
      placePreviewWindow(window, title);
      window.addListener((event) {
        if (event is WindowClosedEvent) {
          _closed(id, preview);
        }
      });
    } else {
      _log.warning('preview $id: its native window was not found');
    }
    await controller.show();
    // Opened from the tray's menu, Studio is not the active app: the new
    // window comes to the front as the key window (seen live 2026-12-05:
    // it opened behind the focus, its title bar grey).
    window?.focus();
  }

  /// Closes every preview window.
  void closeAll() {
    for (final MapEntry<String, _Preview>(key: id, value: p)
        in _open.entries.toList()) {
      if (p.window case final w?) {
        w.close();
      } else {
        _closed(id, p);
      }
    }
  }

  /// The window of [preview] closed: its engine lets the session go.
  void _closed(String id, _Preview preview) {
    if (_open[id] == preview) {
      _open.remove(id);
    }
    preview.controller.invokeMethod<void>(PreviewCall.stop.wire).ignore();
  }
}

final class _Preview {
  _Preview(this.controller, this.window);

  final WindowController controller;

  /// The native window, when it was found.
  final Window? window;
}
