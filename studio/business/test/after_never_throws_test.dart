import 'dart:async';

import 'package:business/redux/app_state.dart';
import 'package:business/redux/common/action.dart';
import 'package:business/redux/problems/actions/add_problem_action.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:models/error_kind.dart';
import 'package:models/fault_report.dart';
import 'package:models/studio_error.dart';

import 'support/fake_wyrm.dart';

/// An action whose own steps after `reduce` throw.
class _StepsThrow extends Action {
  @override
  AppState? reduce() => null;

  @override
  void after() {
    super.after();
    afterSafely(() => throw StateError('a step after reduce'));
  }
}

/// [AddProblemAction] whose `reduce` fails.
class _ProblemFails extends AddProblemAction {
  _ProblemFails() : super(const StudioError(kind: ErrorKind.broker));

  @override
  AppState reduce() => throw StateError('Problems cannot take it');
}

/// async_redux rethrows what `after()` throws after an async gap, as an
/// uncaught error (#142). No `after()` of Studio throws: a step of an
/// override becomes a line in Problems, and a failure to add a Problem is
/// only logged, never added again.
void main() {
  Future<List<Object>> uncaught(Future<void> Function() body) async {
    final errors = <Object>[];
    await runZonedGuarded(() async {
      await body();
      // `_throws` of the store rethrows after a gap
      await Future<void>.delayed(Duration.zero);
      await Future<void>.delayed(Duration.zero);
    }, (e, _) => errors.add(e));
    return errors;
  }

  test('a step of an after() override that throws is a line in Problems, '
      'not an uncaught error', () async {
    final s = fakeStore();
    final errors = await uncaught(() async {
      await s.dispatchAndWait(_StepsThrow());
    });
    expect(errors, isEmpty);
    final items = s.state.problems.items;
    expect(items, hasLength(1));
    expect(items.single.report?.type, 'StateError');
  });

  test('a failure of AddProblemAction is not added again as a Problem '
      '(#142, F5)', () async {
    final s = fakeStore();
    final errors = await uncaught(() async {
      s.dispatchSync(_ProblemFails());
    });
    expect(errors, isEmpty);
    // before, its `after()` added its own failure (and a failure of that
    // again, without bound)
    expect(s.state.problems.items, isEmpty);
  });

  test('two faults that differ only in where they were thrown are two '
      'lines', () {
    StudioError at(String where) => StudioError(
      kind: ErrorKind.studio,
      report: FaultReport(type: 'StateError', line: 'Bad state', where: where),
    );
    final s = fakeStore()
      ..dispatchSync(AddProblemAction(at('flows › load')))
      ..dispatchSync(AddProblemAction(at('links › read')));
    expect(
      [for (final e in s.state.problems.items) e.report!.where],
      ['links › read', 'flows › load'],
    );
  });
}
