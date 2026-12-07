import 'dart:async';

import 'package:wyrm_client/wyrm_client.dart';

import '../../../common/services/interface.dart';
import '../../../wyrm/session.dart';

abstract class AccessWatchServiceListener {
  /// The gateway answered: the request and the roles as they are now.
  void onAccess(AccessAsk ask);

  /// Several reads in a row had no answer; the watch ended.
  void onLost();
}

/// Follows the access request of an account without a role (ADR 0059
/// decision 5): `GET /api/access-request?wait=&have=`, which the gateway
/// holds until its answer differs from the one this side has. Each answer
/// goes to the listener.
///
/// The watch ends by itself on a role (given by an answer to the request,
/// or by hand), on a decline, and after [tries] reads without an answer;
/// [watch] starts it again and [stop] ends it.
class AccessWatchService extends DisposableServiceInterface {
  AccessWatchService({
    required this._listener,
    this.wait = const Duration(seconds: 25),
    this.retry = const Duration(seconds: 5),
  });

  final AccessWatchServiceListener _listener;

  /// How long the gateway may hold one read (its own bound is 25 s).
  final Duration wait;

  /// The pause after a read without an answer.
  final Duration retry;

  /// Reads without an answer, in a row, before the watch gives up.
  static const tries = 3;

  var _run = 0;

  /// Follows the request of [session] from now on; a watch in flight is
  /// replaced.
  void watch(RolelessSession session) {
    unawaited(_follow(session, ++_run));
  }

  /// Ends the watch; an answer still on its way is dropped.
  void stop() => _run++;

  Future<void> _follow(RolelessSession session, int run) async {
    // The sign-in that started this writes its own state first.
    await Future<void>.delayed(Duration.zero);
    AccessAskState? have;
    var failed = 0;
    while (run == _run) {
      final AccessAsk ask;
      try {
        // The first read asks what is; the next ones wait for a change.
        ask = await session.accessAsk(
          wait: have == null ? null : wait,
          have: have,
        );
        failed = 0;
      } on Object catch (e) {
        if (run != _run) {
          return;
        }
        // what was thrown may say the URL it was asked on: its type only
        logger.fine('access request: ${e.runtimeType}');
        if (++failed >= tries) {
          _listener.onLost();
          return;
        }
        await Future<void>.delayed(retry);
        continue;
      }
      if (run != _run) {
        return;
      }
      _listener.onAccess(ask);
      if (ask.roles.isNotEmpty ||
          ask.state == AccessAskState.given ||
          ask.state == AccessAskState.declined) {
        return;
      }
      have = ask.state;
    }
  }

  @override
  Future<void> start() async {
    await super.start();
  }

  @override
  Future<void> dispose() async {
    await super.dispose();
    stop();
  }
}
