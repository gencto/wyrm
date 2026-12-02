import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:flutter/foundation.dart' show listEquals;
import 'package:models/studio_error.dart';

import '../../../wyrm/failures.dart';
import '../../app_state.dart';
import '../../common/action.dart';

/// Adds one failure to Problems (docs/design/specs/errors.md §4): every
/// error, shown in a dialog or not, is a line there until Studio quits.
/// Newest first, at most [problemLimit]. A failure of the same call with
/// the same status as one already listed replaces it (a poll that fails
/// every two seconds is one line, not hundreds). A quiet one also raises a
/// toast.
class AddProblemAction extends Action {
  AddProblemAction(this.error);

  final StudioError error;

  @override
  AppState reduce() => problemAdded(state, error)!;

  /// A failure of this action leaves as a [StudioException] but is not
  /// added to Problems: `Action.wrapError` would record it, and `after()`
  /// would dispatch this action again for it, which could fail again,
  /// without end (#142). The caller's `after()` logs it.
  @override
  Object? wrapError(Object error, StackTrace stackTrace) =>
      studioExceptionOf(error, stackTrace, step: stepName);
}

/// How many problems are kept.
const problemLimit = 200;

/// What makes two failures the same line.
List<Object?> _same(StudioError e) => [
  e.kind,
  e.status?.code,
  e.key,
  e.call,
  e.foreign,
  e.hint,
  e.subject,
  e.thing,
  e.site,
  e.stream,
  // two faults of Studio are two lines: what was thrown, and where
  e.report?.type,
  e.report?.line,
  e.report?.where,
  e.report?.screen,
];

/// [state] with [error] in Problems (see [AddProblemAction]). With
/// [repeatAfter] a failure that is the same line as one added less than
/// that long before [error]'s time is not taken again: null, nothing
/// changes.
AppState? problemAdded(
  AppState state,
  StudioError error, {
  Duration? repeatAfter,
}) {
  final p = state.problems;
  // One that did not come through an action (a stream, a widget that
  // threw) gets its id, time and site here.
  final e = error.copyWith(
    id: error.id == 0 ? nextErrorId() : error.id,
    at: error.at ?? DateTime.now(),
    site: error.site ?? SelectSite(state).viewed,
  );
  final same = _same(e);
  final old = p.items.where((o) => listEquals(_same(o), same)).firstOrNull;
  if (repeatAfter != null &&
      old?.at != null &&
      e.at!.difference(old!.at!) < repeatAfter) {
    return null;
  }
  final items = [
    e,
    ...p.items.where((o) => o.id != old?.id),
  ].take(problemLimit).toIList();
  final toasts = p.toasts.where((id) => id != old?.id).toIList();
  return state.copyWith.problems(
    items: items,
    // The drawer is open: the user is looking at the list.
    unread: p.open || old != null ? p.unread : p.unread + 1,
    toasts: e.quiet ? toasts.add(e.id) : toasts,
  );
}
