import 'dart:async';

import 'package:async_redux/async_redux.dart';
import 'package:business/dependencies.dart';
import 'package:business/redux/app_state.dart';
import 'package:business/wyrm/decode/preview_handoff.dart';
import 'package:desktop_multi_window/desktop_multi_window.dart';
import 'package:flutter/services.dart';
import 'package:logging/logging.dart';
import 'package:window_manager/window_manager.dart';

import 'window.dart';

/// The preview windows of the projects Studio keeps (docs/studio.md §7.9),
/// as the main engine holds them: one window per project, each a Flutter
/// engine of its own (`desktop_multi_window`), which asks this engine for
/// its project and session over [previewChannel] and is told to let the
/// session go when its window closes or the session here ends.
final class PreviewWindows {
  PreviewWindows(this._store);

  final Store<AppState> _store;
  final _open = <String, _Preview>{};
  StreamSubscription<bool>? _ended;

  static const _channel = WindowMethodChannel(
    previewChannel,
    mode: ChannelMode.unidirectional,
  );

  static final _log = Logger('studio.preview');

  AppDependencies get _deps => _store.dependencies! as AppDependencies;

  /// Answers the preview windows, and closes them all when the session
  /// ends (a log-out, an expiry).
  Future<void> install() async {
    await _channel.setMethodCallHandler(_answer);
    _ended = _store.onChange
        .map((s) => SelectSession(s).isAvailable)
        .distinct()
        .where((available) => !available)
        .listen((_) => closeAll());
  }

  Future<void> dispose() async {
    await _ended?.cancel();
    await _channel.setMethodCallHandler(null);
    closeAll();
  }

  /// The one question a preview window asks: its handoff. Null when there
  /// is none to give (no session, no such project): the window says so.
  Future<Object?> _answer(MethodCall call) async {
    final id = previewProjectOf(call.arguments);
    if (call.method != previewHandoffMethod || id == null) {
      throw MissingPluginException('preview: ${call.method}');
    }
    return (await _deps.previewHandoff(id))?.toWire();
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
    preview.controller.invokeMethod<void>(previewStopMethod).ignore();
  }
}

final class _Preview {
  _Preview(this.controller, this.window);

  final WindowController controller;

  /// The native window, when it was found.
  final Window? window;
}
