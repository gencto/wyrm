import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/preload_step.dart';

import '../../app_state.dart';
import '../../common/action.dart';

/// Moves the welcome's preload on (docs/design/specs/login.md §5): [step] is
/// the index in [steps] of the one running ([steps]'s length: all done) and
/// [late] the indexes of the ones that did not finish in time or failed —
/// they go on, or are read again, after Studio opens. [steps] are the steps
/// the role reaches (ADR 0062); null keeps the ones in the state.
class SetPreloadAction extends Action {
  SetPreloadAction(this.step, {this.late = const [], this.steps});

  final int step;
  final List<int> late;
  final List<PreloadStep>? steps;

  @override
  AppState reduce() => state.copyWith.login(
    preload: step,
    preloadLate: late.lock,
    preloadSteps: steps?.lock ?? state.login.preloadSteps,
  );
}
