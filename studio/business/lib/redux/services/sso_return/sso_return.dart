import 'dart:async';

import '../../../common/services/interface.dart';
import '../../../wyrm/sso.dart';

abstract class SsoReturnServiceListener {
  /// The browser came back with an attempt and its one-time code.
  void onReturn(SsoReturned returned);
}

/// The return of a company sign-in from the system browser (ADR 0060,
/// RFC 8252): listens on the platform's [SsoReturnChannel] only while a
/// sign-in is in flight ([listen] … [stop]) and hands each return to the
/// listener. Whether a return is the one waited for is the action's to
/// say (`FinishSsoAction`).
///
/// Listens and stops run in the order they were asked for: a channel is
/// open only once the OS gave it (a port is bound), so a *Cancel* in
/// between would close nothing and leave it open.
class SsoReturnService extends DisposableServiceInterface {
  SsoReturnService({required this._listener, SsoReturnChannel? channel})
    : _given = channel;

  final SsoReturnServiceListener _listener;
  final SsoReturnChannel? _given;

  /// The platform's channel is made on first use: a test or a platform
  /// that never signs in by the browser never touches the plugin.
  late final SsoReturnChannel _channel = _given ?? platformSsoReturn();
  var _open = false;

  /// The last step asked for, while it runs.
  Future<void>? _last;

  /// Starts listening; gives the return address to name at the start of
  /// the sign-in.
  Future<Uri> listen() => _inOrder(() {
    _open = true;
    return _channel.open(_listener.onReturn);
  });

  /// Stops listening (the sign-in ended, or was cancelled).
  Future<void> stop() => _inOrder(() async {
    if (_open) {
      _open = false;
      await _channel.close();
    }
  });

  /// Runs [step] once the one before it ended, also when that one failed.
  Future<T> _inOrder<T>(Future<T> Function() step) async {
    final before = _last;
    final done = Completer<void>();
    _last = done.future;
    try {
      await before;
      return await step();
    } finally {
      if (identical(_last, done.future)) {
        _last = null;
      }
      done.complete();
    }
  }

  @override
  Future<void> start() async {
    await super.start();
  }

  @override
  Future<void> dispose() async {
    await super.dispose();
    await stop();
  }
}
