import 'dart:async';

import 'package:models/view_project_content.dart';

import '../../redux/app_state.dart';

/// How long the views lab is left alone before its project is handed to
/// the preview windows: one push for a burst of edits.
const previewPushWait = Duration(milliseconds: 250);

/// Follows the project the views lab holds (`views.labProject`, unsaved
/// edits included) in the main engine's states and hands it to [send]
/// once it changed and stayed the same for [wait] (docs/studio.md §7.9).
/// The one place the main engine watches for a preview; [send] decides
/// which windows show that project. The session is no part of it.
final class PreviewPush {
  PreviewPush({
    required Stream<AppState> states,
    required AppState now,
    required this.send,
    this.wait = previewPushWait,
  }) : _last = SelectViews(now).labProject {
    _states = states.listen(_changed);
  }

  final void Function(ViewProjectContent project) send;
  final Duration wait;

  late final StreamSubscription<AppState> _states;
  ViewProjectContent? _last;
  ViewProjectContent? _next;
  Timer? _timer;

  void _changed(AppState state) {
    final project = SelectViews(state).labProject;
    if (project == null || project == (_next ?? _last)) {
      return;
    }
    _next = project;
    _timer?.cancel();
    _timer = Timer(wait, _flush);
  }

  void _flush() {
    final next = _next;
    _next = null;
    if (next == null || next == _last) {
      return;
    }
    _last = next;
    send(next);
  }

  /// Stops following; an edit not handed on yet is dropped.
  Future<void> cancel() async {
    _timer?.cancel();
    await _states.cancel();
  }
}
