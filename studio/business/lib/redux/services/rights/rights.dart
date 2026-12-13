import 'dart:async';

import 'package:wyrm_client/wyrm_client.dart';

import '../../../common/services/interface.dart';

abstract class RightsServiceListener {
  /// The gateway sent the session's document (`/api/me`) again: the first
  /// one when the stream opens, then one each time it changed.
  void onIdentity(GatewayIdentity me);
}

/// Follows the gateway's `me` stream (ADR 0062): the grants, `max`, the
/// reach and the admin flag of the session as the gateway's recheck finds
/// them, so a role given or taken shows in Studio within one recheck, and
/// neither side polls for rights. Opened only when the gateway says it
/// serves the stream ([GatewayFeatures.meStream]); an older gateway keeps
/// the identity of the log-in.
class RightsService extends DisposableServiceInterface {
  RightsService({required this._listener});

  final RightsServiceListener _listener;

  StreamSubscription<GatewayIdentity>? _sub;
  var _run = 0;

  /// Follows the `me` stream of [api] when [serves] says the gateway has
  /// it; a stream of an earlier session ends.
  void attach(WyrmApi api, Future<bool> Function() serves) {
    detach();
    unawaited(_open(api, serves, ++_run));
  }

  Future<void> _open(
    WyrmApi api,
    Future<bool> Function() serves,
    int run,
  ) async {
    final bool on;
    try {
      on = await serves();
    } on Object catch (e) {
      logger.fine('me stream: ${e.runtimeType}');
      return;
    }
    if (!on || run != _run) {
      return;
    }
    _sub = api.me().listen(
      _listener.onIdentity,
      // a failed stream leaves the identity of the log-in; the next
      // session opens it again
      onError: (Object e) => logger.fine('me stream: $e'),
    );
  }

  /// Ends the stream.
  void detach() {
    _run++;
    unawaited(_sub?.cancel());
    _sub = null;
  }

  @override
  Future<void> dispose() async {
    await super.dispose();
    detach();
  }
}
