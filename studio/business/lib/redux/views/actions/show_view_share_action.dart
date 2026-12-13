import 'package:models/view_share_fault.dart';

import '../../app_state.dart';
import '../../common/action.dart';

/// What the sharing server does now (ADR 0057): the port it listens on, or
/// why it does not. The setting stays as it is.
class ShowViewShareAction extends Action {
  ShowViewShareAction({this.port, this.fault});

  final int? port;
  final ViewShareFault? fault;

  @override
  AppState? reduce() {
    final was = state.views.share;
    if (was.port == port && was.fault == fault) {
      return null;
    }
    return state.copyWith.views(
      share: was.copyWith(port: port, fault: fault),
    );
  }
}
