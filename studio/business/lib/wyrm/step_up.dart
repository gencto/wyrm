import 'dart:async';
import 'dart:typed_data';

import 'package:models/step_up_deed.dart';
import 'package:models/step_up_line.dart';
import 'package:wyrm_client/wyrm_client.dart';

import 'session.dart';

/// Meets a `confirm_required` refusal (ADR 0050 §1.3): shows the step-up
/// for [lines] (what the refused request does) and answers whether the
/// session was confirmed. Concurrent refusals share one dialog.
typedef StepUpGate = Future<bool> Function(
  WyrmException refusal,
  List<StepUpLine> lines,
);

/// Whether [e] is the gateway asking for a fresh confirmation.
bool isConfirmRequired(Object e) =>
    e is WyrmException && e.code == 'confirm_required';

/// How often one request may meet the step-up: a confirm that the gateway
/// does not take (another process, a restart) does not ask forever.
const _rounds = 2;

/// Runs [call]; a `confirm_required` goes to [gate] with [lines], and after
/// a confirm the same call goes again. A cancelled step-up rethrows the
/// refusal.
Future<T> withStepUp<T>(
  StepUpGate gate,
  List<StepUpLine> Function() lines,
  Future<T> Function() call,
) async {
  for (var round = 0; ; round++) {
    try {
      return await call();
    } on WyrmException catch (e) {
      if (!isConfirmRequired(e) ||
          round >= _rounds ||
          !await gate(e, lines())) {
        rethrow;
      }
    }
  }
}

/// A [WyrmApi] whose writes meet the step-up: a `set` or an `invoke` the
/// gateway refused with `confirm_required` is sent again once the session
/// is confirmed. Reads go straight through.
final class StepUpApi implements WyrmApi {
  StepUpApi(this._inner, this._gate);

  final WyrmApi _inner;
  final StepUpGate _gate;

  @override
  Future<void> set(String key, Value value) => withStepUp(
    _gate,
    () => [
      StepUpLine(
        level: Perm.config,
        deed: StepUpDeed.set(_last(key)),
        key: key,
      ),
    ],
    () => _inner.set(key, value),
  );

  @override
  Stream<Value> invoke(String key, String action, [Value? args]) async* {
    for (var round = 0; ; round++) {
      var sent = false;
      try {
        await for (final v in _inner.invoke(key, action, args)) {
          sent = true;
          yield v;
        }
        return;
      } on WyrmException catch (e) {
        // A refusal comes before any answer; one after an answer is the
        // action's own failure.
        if (sent ||
            !isConfirmRequired(e) ||
            round >= _rounds ||
            !await _gate(e, [
              StepUpLine(
                level: Perm.config,
                deed: StepUpDeed.action(action),
                key: key,
              ),
            ])) {
          rethrow;
        }
      }
    }
  }

  @override
  Stream<ListUpdate> list(String key) => _inner.list(key);

  @override
  Stream<ValEvent> subscribe(String pattern) => _inner.subscribe(pattern);

  @override
  Stream<GatewayIdentity> me() => _inner.me();

  @override
  Future<NodeMeta> meta(String key) => _inner.meta(key);

  @override
  Future<List<Child>> children(String key) => _inner.children(key);

  @override
  Future<List<HistRow>> history(
    String key, {
    required String from,
    String to = '',
    String? agg,
    String? window,
    int? limit,
  }) => _inner.history(
    key,
    from: from,
    to: to,
    agg: agg,
    window: window,
    limit: limit,
  );

  @override
  Future<Value> doc(String key, String suffix) => _inner.doc(key, suffix);

  @override
  Future<void> close() => _inner.close();

  static String _last(String key) => key.split('/').last;
}

/// A [WyrmSession] whose broker calls and user changes meet the step-up
/// (user management is config level, ADR 0050 decision 9).
final class StepUpSession implements WyrmSession {
  StepUpSession(this.inner, StepUpGate gate)
    : _gate = gate,
      api = StepUpApi(inner.api, gate);

  /// The session as the gateway gave it.
  final WyrmSession inner;
  final StepUpGate _gate;

  @override
  final WyrmApi api;

  Future<T> _guard<T>(
    StepUpDeed deed,
    String key,
    Future<T> Function() call,
  ) => withStepUp(
    _gate,
    () => [StepUpLine(level: Perm.config, deed: deed, key: key)],
    call,
  );

  @override
  Stream<bool> get connection => inner.connection;

  @override
  Future<void> get ended => inner.ended;

  @override
  GatewayAddress get base => inner.base;

  @override
  Future<GatewayIdentity> identity() => inner.identity();

  @override
  Future<List<GatewayUser>> users() => inner.users();

  @override
  Future<void> addUser(String name, String password, List<String> roles) =>
      _guard(
        StepUpDeed.addUser(name),
        'user:$name',
        () => inner.addUser(name, password, roles),
      );

  @override
  Future<void> removeUser(String name) => _guard(
    StepUpDeed.removeUser(name),
    'user:$name',
    () => inner.removeUser(name),
  );

  @override
  Future<void> setUserRoles(String name, List<String> roles) => _guard(
    StepUpDeed.setRoles(name),
    'user:$name',
    () => inner.setUserRoles(name, roles),
  );

  @override
  Future<void> setUserPassword(String name, String password) => _guard(
    StepUpDeed.setPassword(name),
    'user:$name',
    () => inner.setUserPassword(name, password),
  );

  @override
  Future<void> setUserDisabled(String name, {required bool disabled}) => _guard(
    disabled ? StepUpDeed.disableUser(name) : StepUpDeed.enableUser(name),
    'user:$name',
    () => inner.setUserDisabled(name, disabled: disabled),
  );

  @override
  Future<String> addDevice({
    required String site,
    required String user,
    required String name,
    required DevicePlatform platform,
    required DeviceAlg alg,
    required Uint8List publicKey,
    required Future<Uint8List> Function(Uint8List message) sign,
  }) => inner.addDevice(
    site: site,
    user: user,
    name: name,
    platform: platform,
    alg: alg,
    publicKey: publicKey,
    sign: sign,
  );

  @override
  Future<void> unlock({
    required String site,
    required String user,
    required String device,
    required Future<Uint8List> Function(Uint8List message) sign,
  }) => inner.unlock(site: site, user: user, device: device, sign: sign);

  @override
  Future<void> confirmWithDevice({
    required WyrmException e,
    required String site,
    required String user,
    required String device,
    required Future<Uint8List> Function(Uint8List message) sign,
  }) => inner.confirmWithDevice(
    e: e,
    site: site,
    user: user,
    device: device,
    sign: sign,
  );

  @override
  Future<void> confirmWithPassword(String password) =>
      inner.confirmWithPassword(password);

  @override
  Future<List<GatewayDevice>> devices() => inner.devices();

  @override
  Future<List<GatewayDevice>> userDevices(String name) =>
      inner.userDevices(name);

  @override
  Future<void> removeDevice(String id) => _guard(
    const StepUpDeed.removeDevice(),
    'device:$id',
    () => inner.removeDevice(id),
  );

  @override
  Future<void> signOutEverywhere() => inner.signOutEverywhere();

  @override
  late final SignInCalls signIn = _StepUpSignIn(inner.signIn, _guard);

  @override
  late final ViewerCalls viewers = _StepUpViewers(inner.viewers, _guard);

  @override
  Future<void> close() => inner.close();
}

/// Access › Sign-in behind the step-up: who may sign in and with which
/// role is config level (ADR 0060, ADR 0050 decision 9). Reads and tests
/// go straight through.
final class _StepUpSignIn implements SignInCalls {
  const _StepUpSignIn(this._inner, this._guard);

  final SignInCalls _inner;
  final Future<T> Function<T>(
    StepUpDeed deed,
    String key,
    Future<T> Function() call,
  )
  _guard;

  @override
  Future<SignInSettings> settings() => _inner.settings();

  @override
  Future<void> addMethod(SignInMethodRecord method, {String? secret}) => _guard(
    StepUpDeed.set(method.id),
    'sign-in:${method.id}',
    () => _inner.addMethod(method, secret: secret),
  );

  @override
  Future<void> editMethod(SignInMethodRecord method, {String? secret}) =>
      _guard(
        StepUpDeed.set(method.id),
        'sign-in:${method.id}',
        () => _inner.editMethod(method, secret: secret),
      );

  @override
  Future<void> removeMethod(String id) => _guard(
    StepUpDeed.set(id),
    'sign-in:$id',
    () => _inner.removeMethod(id),
  );

  @override
  Future<SignInTestResult> testMethod(
    String id, {
    String? user,
    String? password,
  }) => _inner.testMethod(id, user: user, password: password);

  @override
  Future<SsoStarted> ssoStart(
    String id, {
    required SsoPurpose purpose,
    required Uri returnTo,
    required String challenge,
  }) => _inner.ssoStart(
    id,
    purpose: purpose,
    returnTo: returnTo,
    challenge: challenge,
  );

  @override
  Future<SsoTest> ssoTestResult({
    required String attempt,
    required String code,
    required String verifier,
  }) => _inner.ssoTestResult(attempt: attempt, code: code, verifier: verifier);

  @override
  Future<void> ssoConfirm({
    required String attempt,
    required String code,
    required String verifier,
  }) => _inner.ssoConfirm(attempt: attempt, code: code, verifier: verifier);

  @override
  Future<void> setLocalMode(LocalMode? mode) => _guard(
    const StepUpDeed.set(_localKey),
    'sign-in:$_localKey',
    () => _inner.setLocalMode(mode),
  );

  @override
  Future<List<AccessRequest>> requests() => _inner.requests();

  @override
  Future<void> give(
    String id,
    String role, {
    required String user,
    int? until,
  }) => _guard(
    StepUpDeed.setRoles(user),
    'user:$user',
    () => _inner.give(id, role, user: user, until: until),
  );

  @override
  Future<void> decline(String id) => _inner.decline(id);

  @override
  Future<GatewayUserDetail> user(String name) => _inner.user(name);

  @override
  Future<void> addHandRole(String name, String role, {int? until}) => _guard(
    StepUpDeed.setRoles(name),
    'user:$name',
    () => _inner.addHandRole(name, role, until: until),
  );

  @override
  Future<void> dropHandRole(String name, String role) => _guard(
    StepUpDeed.setRoles(name),
    'user:$name',
    () => _inner.dropHandRole(name, role),
  );

  @override
  Future<void> signOutUser(String name) => _inner.signOutUser(name);

  /// What the step-up names for the local accounts' mode.
  static const _localKey = 'local';
}

/// The viewer servers behind the step-up: whom the site's CA vouches for
/// is config level (ADR 0078). The list and the cut session go straight
/// through.
final class _StepUpViewers implements ViewerCalls {
  const _StepUpViewers(this._inner, this._guard);

  final ViewerCalls _inner;
  final Future<T> Function<T>(
    StepUpDeed deed,
    String key,
    Future<T> Function() call,
  )
  _guard;

  @override
  Future<List<GatewayViewer>> list() => _inner.list();

  @override
  Future<ViewerRegistered> add({
    required String name,
    required List<String> names,
    required int port,
    required String csr,
  }) => _guard(
    StepUpDeed.addViewer(name),
    'viewer:$name',
    () => _inner.add(name: name, names: names, port: port, csr: csr),
  );

  @override
  Future<void> setEnabled(String id, String name, {required bool enabled}) =>
      _guard(
        enabled
            ? StepUpDeed.enableViewer(name)
            : StepUpDeed.disableViewer(name),
        'viewer:$id',
        () => _inner.setEnabled(id, name, enabled: enabled),
      );

  @override
  Future<void> remove(String id, String name) => _guard(
    StepUpDeed.removeViewer(name),
    'viewer:$id',
    () => _inner.remove(id, name),
  );

  @override
  Future<GatewaySession> cut({
    required String project,
    required Iterable<String> keys,
    required bool write,
  }) => _inner.cut(project: project, keys: keys, write: write);
}
