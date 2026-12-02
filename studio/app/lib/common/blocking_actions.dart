import 'package:async_redux/async_redux.dart';
import 'package:business/redux/app_state.dart';
import 'package:business/redux/common/action.dart' show BlockingAction;
import 'package:flutter/foundation.dart' show visibleForTesting;

/// The actions that cover the app with the modal barrier while they run:
/// what `TopLevelPageConnector` asks the store about.
///
/// **A list, because the store cannot be asked about a mixin.**
/// `Store.isWaiting` compares exact runtime types, so "any action with
/// `BlockingAction`" is not a question it answers; it answers for a list of
/// types. An action says it blocks with the `BlockingAction` mixin *and*
/// stands here. Two checks hold the two together:
///
/// - [BlockingActionCheck] asserts, in a debug build, when an action with
///   the mixin is dispatched and its exact type is not listed: whatever
///   form gave it the mixin (a `with` clause, a subclass of a blocking
///   action, a mixin of its own that has it).
/// - `test/blocking_actions_test.dart` reads the sources of `business` and
///   `app` and fails while a class whose own `with` clause names the mixin
///   is not listed, or a listed type does not have it in that clause. It
///   sees the plain form only; the assert sees every form, but only of an
///   action that runs.
///
/// Empty today: the log-in page shows its own progress
/// (docs/design/specs/login.md §3.6–3.7) and no other action blocks.
List<Type> get blockingActions => _inTest ?? _blockingActions;

const _blockingActions = <Type>[];

List<Type>? _inTest;

/// In a test of the barrier: the list it covers the app for in place of
/// the app's own (null: the app's own again). Only a test may call it: the
/// analyzer refuses a `@visibleForTesting` member in app code.
@visibleForTesting
set blockingActionsInTest(List<Type>? types) => _inTest = types;

/// Asserts (debug builds) that an action with `BlockingAction` is in
/// [blockingActions] when it starts: one that is not would run with no
/// barrier, and nothing else would say so.
class BlockingActionCheck extends ActionObserver<AppState> {
  @override
  void observe(
    ReduxAction<AppState> action,
    int dispatchCount, {
    bool ini = false,
  }) {
    assert(
      !ini ||
          action is! BlockingAction ||
          blockingActions.contains(action.runtimeType),
      '${action.runtimeType} has BlockingAction but is not in '
      'blockingActions (app/lib/common/blocking_actions.dart): the barrier '
      'would not rise for it',
    );
  }
}
