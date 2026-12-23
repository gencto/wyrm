import 'package:flutter/foundation.dart' show protected;

import '../../../wyrm/drafts/draft_guard.dart';
import '../../app_state.dart';
import '../../common/action.dart';

/// An action that changes what the inbox shows without the person's hand:
/// the state it returns holds [guard], and the buttons wait for its end.
mixin GuardsDrafts on Action {
  DraftGuard? _guard;

  @protected
  DraftGuard guard() => _guard = DraftGuard();

  @override
  void after() {
    super.after();
    if (_guard case final g?) {
      afterSafely(() => dispatch(_EndGuardAction(g)));
    }
  }
}

/// The page of the inbox came to the front by no hand of the person.
class GuardDraftsAction extends Action with GuardsDrafts {
  @override
  AppState? reduce() => state.copyWith.drafts(guard: guard());
}

class _EndGuardAction extends Action {
  _EndGuardAction(this.guard) : super(quiet: true);

  final DraftGuard guard;

  @override
  Future<AppState?> reduce() async {
    await Future<void>.delayed(DraftGuard.life);
    return identical(state.drafts.guard, guard)
        ? state.copyWith.drafts(guard: null)
        : null;
  }
}
