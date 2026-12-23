import 'package:models/view_share_fault.dart';

import '../../app_state.dart';
import '../../common/action.dart';

/// What the sharing server does now (ADR 0057): the port it listens on, or
/// why it does not. The setting stays as it is.
class ShowViewShareAction extends Action {
  ShowViewShareAction({
    this.port,
    this.fault,
    this.host,
    this.fingerprint,
    this.certified = false,
  });

  final int? port;
  final ViewShareFault? fault;

  /// There while it listens for other computers.
  final String? host;
  final String? fingerprint;

  /// It presents the certificate of the site's CA (ADR 0078).
  final bool certified;

  @override
  AppState? reduce() {
    final was = state.views.share;
    final now = was.copyWith(
      port: port,
      fault: fault,
      host: host,
      fingerprint: fingerprint,
      certified: certified,
    );
    return now == was ? null : state.copyWith.views(share: now);
  }
}
