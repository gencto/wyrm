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
  /// and *Open* in Views open them; null where there are none (the web, a
  /// test).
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

  /// What a preview window asks: its handoff (null when there is none to
  /// give: no session, no such project; the window says so), or to keep
  /// its window in focus or let it go.
  Future<Object?> _answer(MethodCall call) async {
    switch (PreviewCall.fromWire(call.method)) {
      case .handoff:
        final id = previewProjectOf(call.arguments);
        if (id == null) {
          break;
        }
        final handoff = (await _deps.previewHandoff(id))?.placed(
          window: _open[id]?.window?.id,
          focused: (await _deps.viewProjects.focused()).contains(id),
        );
        _log.fine('preview $id: handoff ${handoff == null ? 'no' : 'given'}');
        return handoff?.toWire();
      case .focus:
        final f = previewFocusOf(call.arguments);
        if (f == null) {
          break;
        }
        await keepInFocus(f.id, on: f.on);
        return null;
      case .stop || .project || null:
        break;
    }
    throw MissingPluginException('preview: ${call.method}');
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

  /// The native window of the project [id]'s preview, when one is open.
  @visibleForTesting
  Window? windowOf(String id) => _open[id]?.window;

  /// Keeps the preview window of the project [id] in focus ([on]: over the
  /// other windows, active now and whenever it opens) or lets it go; the
  /// choice is kept with the project.
  Future<void> keepInFocus(String id, {required bool on}) async {
    await _deps.viewProjects.setFocused(id, on: on);
    if (_open[id]?.window case final w?) {
      w.isAlwaysOnTop = on;
      if (on) {
        w.focus();
      }
    }
  }

  /// Shows the preview window of the project [id] (titled [title]): the
  /// one open already, in front, or a new one.
  ///
  /// By default the window opens in front of the others without taking
  /// the focus from the work in hand, and stays a window like any other;
  /// a project whose window keeps the focus (its header's menu) opens on
  /// top and active (owner, 2026-12-05).
  Future<void> open(String id, String title) async {
    final focused = (await _deps.viewProjects.focused()).contains(id);
    if (_open[id] case final had?) {
      _show(had.window, had.controller, focused: focused);
      return;
    }
    const windows = WindowManager.instance;
    final all = windows.getAll();
    final before = {for (final w in all) w.id};
    // The window in use, to give the focus back to when the preview does
    // not keep it: the new window becomes key when Studio is the active
    // app (desktop_multi_window orders it front).
    final inUse = all.where((w) => w.isFocused).firstOrNull;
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
      placePreviewWindow(window, title, focused: focused);
      window.addListener((event) {
        if (event is WindowClosedEvent) {
          _closed(id, preview);
        }
      });
    } else {
      _log.warning('preview $id: its native window was not found');
    }
    _show(window, controller, focused: focused);
    if (!focused && inUse != null && window != null) {
      // The engine of the new window takes the key once it runs: give it
      // back after that, to the window that had it.
      await Future<void>.delayed(const Duration(milliseconds: 400));
      if (window.isFocused) {
        inUse.focus();
      }
    }
  }

  /// Brings [window] to the front: active when it keeps the focus, else
  /// without taking the focus from the window in use.
  void _show(
    Window? window,
    WindowController controller, {
    required bool focused,
  }) {
    if (window == null) {
      controller.show().ignore();
    } else if (focused) {
      window
        ..show()
        ..focus();
    } else {
      window.showInactive();
    }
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
