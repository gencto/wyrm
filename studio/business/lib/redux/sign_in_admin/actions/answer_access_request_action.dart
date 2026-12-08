import 'package:wyrm_client/wyrm_client.dart';

import '../../../wyrm/sign_in.dart';
import '../../app_state.dart';
import '../../common/action.dart';

/// Answers an access request (`POST /api/access-requests/<id>/give` or
/// `/decline`): a role, for good or until a time, or a decline. The
/// asker's Studio goes in, or shows the decline, by itself. The requests
/// are read again afterwards.
class AnswerAccessRequestAction extends Action with WaitingAction {
  /// Gives the asker of [request] the [role], until [until] (seconds since the
  /// epoch) when given.
  AnswerAccessRequestAction.give(
    this.request, {
    required String this.role,
    this.until,
  });

  /// Declines [request].
  AnswerAccessRequestAction.decline(this.request) : role = null, until = null;

  final AccessRequest request;
  final String? role;
  final int? until;

  @override
  Future<AppState?> reduce() async {
    await signInCall<void>(
      this,
      'access-requests',
      (c) => switch (role) {
        final r? => c.give(request.id, r, user: request.user, until: until),
        null => c.decline(request.id),
      },
      thing: request.user,
      write: true,
    );
    return signInAdminRead(this);
  }
}
