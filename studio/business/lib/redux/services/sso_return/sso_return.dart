import '../../../common/services/interface.dart';
import '../../../wyrm/sso.dart';

abstract class SsoReturnServiceListener {
  /// The browser came back with an attempt and its one-time code.
  void onReturn(SsoReturned returned);
}

/// The return of a company sign-in from the system browser (ADR 0059,
/// RFC 8252): listens on the platform's [SsoReturnChannel] only while a
/// sign-in is in flight ([listen] … [stop]) and hands each return to the
/// listener. Whether a return is the one waited for is the action's to
/// say (`FinishSsoAction`).
class SsoReturnService extends DisposableServiceInterface {
  SsoReturnService({required this._listener, SsoReturnChannel? channel})
    : _given = channel;

  final SsoReturnServiceListener _listener;
  final SsoReturnChannel? _given;

  /// The platform's channel is made on first use: a test or a platform
  /// that never signs in by the browser never touches the plugin.
  late final SsoReturnChannel _channel = _given ?? platformSsoReturn();
  var _open = false;

  /// Starts listening; gives the return address to name at the start of
  /// the sign-in.
  Future<Uri> listen() {
    _open = true;
    return _channel.open(_listener.onReturn);
  }

  /// Stops listening (the sign-in ended, or was cancelled).
  Future<void> stop() async {
    if (_open) {
      _open = false;
      await _channel.close();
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
