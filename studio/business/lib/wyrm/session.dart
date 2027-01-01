import 'dart:async';
import 'dart:io';
import 'dart:typed_data';

import 'package:flutter/foundation.dart' show kIsWeb;
import 'package:logging/logging.dart';
import 'package:models/answer_fault.dart';
import 'package:models/gateway_field_problem.dart';
import 'package:wyrm_client/wyrm_client.dart';

import 'access_token.dart';
import 'discovery.dart';
import 'ip_literal.dart';

/// One logged-in gateway session: the live client and the identity.
///
/// The interface exists so an action can be tested without a gateway: tests
/// hand `AppDependencies` a [WyrmLogin] that returns a fake.
abstract interface class WyrmSession {
  /// Every broker call goes through this (ADR 0037, docs/studio.md §5.3).
  WyrmApi get api;

  /// `true` while the WebSocket is open; `false` while it reconnects.
  Stream<bool> get connection;

  /// Completes when the gateway no longer knows this session (it ended, or
  /// its user was signed out). Never for one closed here.
  Future<void> get ended;

  /// The gateway in use.
  GatewayAddress get base;

  /// Who the user is on this gateway (`GET /api/me`).
  Future<GatewayIdentity> identity();

  /// The gateway's users (`/api/users`, admin only).
  Future<List<GatewayUser>> users();

  /// Adds a user with [password] and [roles].
  Future<void> addUser(String name, String password, List<String> roles);

  /// Removes a user.
  Future<void> removeUser(String name);

  /// Sets a user's roles.
  Future<void> setUserRoles(String name, List<String> roles);

  /// Sets a user's password.
  Future<void> setUserPassword(String name, String password);

  /// Disables or enables a user.
  Future<void> setUserDisabled(String name, {required bool disabled});

  // ---- ADR 0050: device keys and the step-up ----

  /// Registers a new device key of this user; [sign] signs the register
  /// nonce with the new key. Returns the gateway's device id. Needs a
  /// password check in the last 5 minutes (`password_required`).
  Future<String> addDevice({
    required String site,
    required String user,
    required String name,
    required DevicePlatform platform,
    required DeviceAlg alg,
    required Uint8List publicKey,
    required Future<Uint8List> Function(Uint8List message) sign,
  });

  /// An idle unlock: a device login that keeps this session.
  Future<void> unlock({
    required String site,
    required String user,
    required String device,
    required Future<Uint8List> Function(Uint8List message) sign,
  });

  /// A step-up with the device key for the `confirm_required` refusal [e].
  Future<void> confirmWithDevice({
    required WyrmException e,
    required String site,
    required String user,
    required String device,
    required Future<Uint8List> Function(Uint8List message) sign,
  });

  /// A step-up with the password (also an idle unlock without a key, and a
  /// fresh password check before a registration); a wrong one throws
  /// `bad_password`.
  Future<void> confirmWithPassword(String password);

  /// The devices of this user.
  Future<List<GatewayDevice>> devices();

  /// The devices of [name] (admin).
  Future<List<GatewayDevice>> userDevices(String name);

  /// Turns off, forgets or (an admin, another user's) removes a device.
  Future<void> removeDevice(String id);

  /// Ends every session of the user and signs out every device.
  Future<void> signOutEverywhere();

  /// Access › Sign-in (ADR 0060): the company sign-in methods, the access
  /// requests and a person's company account. Admin only.
  SignInCalls get signIn;

  /// The viewer servers the gateway knows, and a session cut to one
  /// project (ADR 0078).
  ViewerCalls get viewers;

  /// Close the client and the HTTP connection.
  Future<void> close();
}

/// The gateway's viewer servers (ADR 0078): the records are for an
/// administrator, [cut] for every person. A refusal throws a
/// [WyrmException] with its `viewerRefusal`.
abstract interface class ViewerCalls {
  /// The records, the oldest first.
  Future<List<GatewayViewer>> list();

  /// Registers a viewer server by its certificate request (PEM).
  Future<ViewerRegistered> add({
    required String name,
    required List<String> names,
    required int port,
    required String csr,
  });

  /// Enables or disables the record [id], called [name].
  Future<void> setEnabled(String id, String name, {required bool enabled});

  /// Removes the record [id], called [name].
  Future<void> remove(String id, String name);

  /// A session of this person that reaches only [keys] of [project], up
  /// to `write` with [write]. It ends with this session.
  Future<GatewaySession> cut({
    required String project,
    required Iterable<String> keys,
    required bool write,
  });
}

/// The calls of Access › Sign-in (ADR 0060), all for an administrator of
/// the gateway.
abstract interface class SignInCalls {
  /// The methods as stored (never a secret) and the local accounts' mode.
  Future<SignInSettings> settings();

  /// Adds [method]; [secret] is its client secret or bind password.
  Future<void> addMethod(SignInMethodRecord method, {String? secret});

  /// Changes [method]; a null [secret] keeps the stored one.
  Future<void> editMethod(SignInMethodRecord method, {String? secret});

  /// Removes the method [id].
  Future<void> removeMethod(String id);

  /// Tests the method [id] step by step; with [user] and [password] an
  /// LDAP test also finds and binds that person.
  Future<SignInTestResult> testMethod(
    String id, {
    String? user,
    String? password,
  });

  /// Starts a browser sign-in of this session's user with the OIDC method
  /// [id]: *Sign in as you to test*, or a step-up.
  Future<SsoStarted> ssoStart(
    String id, {
    required SsoPurpose purpose,
    required Uri returnTo,
    required String challenge,
  });

  /// What the IdP said of the admin in a test sign-in; no session starts.
  Future<SsoTest> ssoTestResult({
    required String attempt,
    required String code,
    required String verifier,
  });

  /// The end of a [SsoPurpose.confirm] sign-in: the gateway checked that
  /// the IdP signed in this session's own account again, and counts the
  /// session as confirmed (ADR 0060). Throws when it did not.
  Future<void> ssoConfirm({
    required String attempt,
    required String code,
    required String verifier,
  });

  /// Who may log in with a local account; null goes back to the file's.
  Future<void> setLocalMode(LocalMode? mode);

  /// The access requests, newest first.
  Future<List<AccessRequest>> requests();

  /// Gives the asker of request [id] ([user]) the [role], until [until]
  /// (seconds since the epoch) when given.
  Future<void> give(String id, String role, {required String user, int? until});

  /// Declines the request [id].
  Future<void> decline(String id);

  /// One person: where the account comes from, groups, roles by hand.
  Future<GatewayUserDetail> user(String name);

  /// Adds [role] by hand to the company account [name].
  Future<void> addHandRole(String name, String role, {int? until});

  /// Drops the by-hand [role] of [name].
  Future<void> dropHandRole(String name, String role);

  /// Ends every session of [name].
  Future<void> signOutUser(String name);
}

/// A session of an account that has no role on the site yet (ADR 0060
/// decision 5): it reaches `/api/me` and its own access request only, and
/// has no broker client until a role is given.
abstract interface class RolelessSession {
  /// The gateway in use.
  GatewayAddress get base;

  /// The groups the IdP or the directory sent.
  List<String> get groups;

  /// Who the account is (`GET /api/me`): its name, and no role.
  Future<GatewayIdentity> identity();

  /// Asks the administrators for access; returns the request's id.
  Future<String> askAccess(String message);

  /// The state of this account's request and its roles now. With [wait]
  /// the gateway holds the answer until it differs from [have].
  Future<AccessAsk> accessAsk({Duration? wait, AccessAskState? have});

  /// The full session, once a role was given.
  Future<WyrmSession> enter();

  /// Drops the session.
  Future<void> close();
}

/// What a sign-in opened.
sealed class SignedIn {
  const SignedIn();
}

/// A session with a role: Studio goes in.
final class SignedInSession extends SignedIn {
  const SignedInSession(this.session);

  final WyrmSession session;
}

/// A session without a role: the no-role screen.
final class SignedInNoRole extends SignedIn {
  const SignedInNoRole(this.session);

  final RolelessSession session;
}

/// A gateway's address: its URL, which never holds `user:password@`. It is
/// made only by [parseGateways], which refuses a URL with credentials, so a
/// gateway that travels as one (the login, the session, the site on
/// screen, an error's object, the log) never has them.
final class GatewayAddress {
  const GatewayAddress._(this.uri);

  /// The URL: scheme, host, port and path, no user info.
  final Uri uri;

  /// `https://plant.local:8445`.
  String get text => uri.toString();

  /// `https://plant.local:8445`, without the path.
  String get origin => uri.origin;

  @override
  bool operator ==(Object other) => other is GatewayAddress && other.uri == uri;

  @override
  int get hashCode => uri.hashCode;

  @override
  String toString() => text;
}

/// What another engine of Studio needs to carry on a session (a preview
/// window, docs/studio.md §7.9): the gateway in use and its session. Its
/// [toString] leaves the session out; never log [held]`.session`.
final class GatewayHandoff {
  const GatewayHandoff({required this.base, required this.held});

  final GatewayAddress base;
  final GatewaySession held;

  @override
  String toString() => 'GatewayHandoff($base)';
}

/// The handoff of [session], or null for a session that is not a
/// gateway's (a test's fake).
GatewayHandoff? handoffOf(WyrmSession session) => switch (session) {
  final _GatewaySession s => GatewayHandoff(base: s.base, held: s._gw.held),
  _ => null,
};

/// The gateway [text] names, or null when it is no address of a gateway
/// (one URL, no `user:password@`).
GatewayAddress? gatewayOf(String text) => switch (parseGateways(text)) {
  [final one] => one,
  _ => null,
};

/// What a timed `GET <gateway>/api/me` without a session found
/// (docs/design/specs/login.md §6).
final class GatewayProbe {
  const GatewayProbe.answered(int this.ms) : why = null;

  const GatewayProbe.noAnswer(AnswerFault this.why) : ms = null;

  /// How long the gateway took to answer; null when it did not.
  final int? ms;

  /// Why there is no answer; the screen says it.
  final AnswerFault? why;

  bool get answered => ms != null;
}

/// Opens a [WyrmSession]: the first of the gateways that accepts the login.
abstract interface class WyrmLogin {
  /// A password login. [device] names this computer's device key, so the
  /// gateway notes that it saw the password (`password_due` clears).
  /// [method] is `local` or the id of an LDAP method (ADR 0060); null
  /// lets the gateway pick by the name. A refusal throws a
  /// [WyrmException] with its `signInRefusal` and `facts`.
  Future<SignedIn> open(
    List<GatewayAddress> gateways, {
    required String user,
    required String password,
    String? device,
    String? method,
  });

  /// Starts a company sign-in with the OIDC method [id] on [gateway]:
  /// the URL to open in the browser and the attempt (RFC 8252). On a page
  /// of a viewer server [returnTo] is its record and [viewerName] the host
  /// the browser is on (ADR 0078).
  Future<SsoStarted> ssoStart(
    GatewayAddress gateway,
    String id, {
    required Uri returnTo,
    required String challenge,
    String? device,
    String? viewerName,
  });

  /// The session of a finished company sign-in: the one-time [code] the
  /// browser brought back, and the [verifier] of the challenge.
  Future<SignedIn> ssoOpen(
    GatewayAddress gateway, {
    required String attempt,
    required String code,
    required String verifier,
  });

  /// A device login on [gateway] (ADR 0050 §1.2): a challenge, the bytes
  /// [sign] gives for it (the OS prompt), the session. A refusal throws a
  /// [WyrmException] with its `code`.
  Future<WyrmSession> openWithDevice(
    GatewayAddress gateway, {
    required String site,
    required String user,
    required String device,
    required Future<Uint8List> Function(Uint8List message) sign,
  });

  /// `GET /api/info` of [gateway] without a session, or null when it does
  /// not answer it (no gateway there, or one older than ADR 0050) or
  /// answers something that is not one (logged with the field). Never
  /// throws.
  Future<GatewayInfo?> info(GatewayAddress gateway, {Duration timeout});

  /// Asks [gateway] for `/api/me` without a session and times the answer. A
  /// 401 means a gateway is there; anything else within [timeout] is no
  /// answer. Never throws.
  Future<GatewayProbe> probe(GatewayAddress gateway, {Duration timeout});

  /// Whether [other] is the gateway of [session], whose identity is [me]:
  /// it knows that very session, as the same user of the same site, names
  /// [other] as its own address, and has the CA of the code [ca], the one
  /// pinned for the session's own address (ADR 0080). The session alone
  /// proves nothing: a gateway in between can log in at [other] itself and
  /// pass that session on, but it has a CA of its own. No answer within
  /// [timeout] is false. Never throws.
  Future<bool> isSameGateway(
    WyrmSession session,
    GatewayIdentity me,
    GatewayAddress other, {
    required String ca,
    Duration timeout,
  });
}

/// The probe over [net], the browser's `fetch`: a browser tells a page only
/// that nothing came, never why (a refused connection, a certificate it does
/// not trust and a wrong name are one error).
Future<GatewayProbe> probeOver(
  GatewayNet net,
  GatewayAddress gateway, {
  required Duration timeout,
}) async {
  final watch = Stopwatch()..start();
  try {
    final res = await net
        .send('GET', gateway.uri.resolve('/api/me'))
        .timeout(timeout);
    return res.status == HttpStatus.unauthorized || res.status == HttpStatus.ok
        ? GatewayProbe.answered(watch.elapsedMilliseconds)
        : GatewayProbe.noAnswer(AnswerFault.http(res.status));
  } on TimeoutException {
    return const GatewayProbe.noAnswer(AnswerFault.timedOut());
  } on Object {
    return const GatewayProbe.noAnswer(AnswerFault.noRoute());
  }
}

/// The real login: `WyrmGateway.loginAny` and a reconnecting client.
///
/// Every connection goes through [trust]: an origin with a pinned CA
/// trusts that CA alone, and its name may stand for an address
/// (ADR 0050 §2.3, decision 10). The probe of login.md §6 uses the same
/// client, so a pinned gateway answers it, and so do the device calls of
/// ADR 0050 §1 (`/api/info`, the device login, and every call of a session
/// made by it: register, unlock, confirm, the device list).
final class GatewayLogin implements WyrmLogin {
  const GatewayLogin({this.trust});

  /// The pins in force when a connection opens; none when null.
  final GatewayTrust Function()? trust;

  /// The client of a connection; null on the web, where the browser makes
  /// the connections and decides what it trusts (the viewer of published
  /// views, ADR 0057: `dart:io` has no client there).
  HttpClient? _client({Duration? timeout}) => kIsWeb
      ? null
      : (trust?.call() ?? const GatewayTrust()).client(timeout: timeout);

  @override
  Future<SignedIn> open(
    List<GatewayAddress> gateways, {
    required String user,
    required String password,
    String? device,
    String? method,
  }) async {
    final gw = await WyrmGateway.loginAny(
      [for (final g in gateways) g.uri],
      user: user,
      password: password,
      device: device,
      method: method,
      http: _client(),
    );
    return _signedIn(gw, gateways);
  }

  @override
  Future<SsoStarted> ssoStart(
    GatewayAddress gateway,
    String id, {
    required Uri returnTo,
    required String challenge,
    String? device,
    String? viewerName,
  }) async {
    final http = _client();
    try {
      return await WyrmGateway.ssoStart(
        gateway.uri,
        id,
        returnTo: returnTo.toString(),
        challenge: challenge,
        device: device,
        viewerName: viewerName,
        http: http,
      );
    } finally {
      http?.close(force: true);
    }
  }

  @override
  Future<SignedIn> ssoOpen(
    GatewayAddress gateway, {
    required String attempt,
    required String code,
    required String verifier,
  }) async {
    final http = _client();
    final WyrmGateway gw;
    try {
      gw = await WyrmGateway.ssoLogin(
        gateway.uri,
        attempt: attempt,
        code: code,
        verifier: verifier,
        http: http,
      );
    } catch (_) {
      http?.close(force: true);
      rethrow;
    }
    return _signedIn(gw, [gateway]);
  }

  /// What [gw] opened: a session, or one without a role (no broker client
  /// yet: the gateway refuses its socket).
  Future<SignedIn> _signedIn(WyrmGateway gw, List<GatewayAddress> asked) async {
    if (gw.noRole) {
      final base = asked.where((g) => g.origin == gw.base.origin).firstOrNull;
      return SignedInNoRole(_GatewayRoleless(gw, base ?? asked.first));
    }
    return SignedInSession(await _session(gw, asked));
  }

  @override
  Future<WyrmSession> openWithDevice(
    GatewayAddress gateway, {
    required String site,
    required String user,
    required String device,
    required Future<Uint8List> Function(Uint8List message) sign,
  }) async {
    final http = _client();
    final WyrmGateway gw;
    try {
      gw = await WyrmGateway.loginWithDevice(
        gateway.uri,
        site: site,
        user: user,
        device: device,
        sign: sign,
        http: http,
      );
    } catch (_) {
      http?.close(force: true);
      rethrow;
    }
    return _session(gw, [gateway]);
  }

  /// Carries on the session another engine of Studio logged in (a preview
  /// window, docs/studio.md §7.9): no login of its own, the same bearer.
  Future<WyrmSession> resume(GatewayHandoff handoff) => _session(
    WyrmGateway.resume(handoff.base.uri, handoff.held, http: _client()),
    [handoff.base],
  );

  /// The session on [gw], whose base is the one of [asked] it opened on.
  Future<WyrmSession> _session(
    WyrmGateway gw,
    List<GatewayAddress> asked,
  ) async {
    try {
      final client = await gw.client();
      final base = asked.where((g) => g.origin == gw.base.origin).firstOrNull;
      return _GatewaySession(gw, client, base ?? asked.first);
    } catch (_) {
      gw.dispose();
      rethrow;
    }
  }

  @override
  Future<GatewayInfo?> info(
    GatewayAddress gateway, {
    Duration timeout = const Duration(seconds: 5),
  }) async {
    final http = _client(timeout: timeout);
    try {
      return await WyrmGateway.gatewayInfo(
        gateway.uri,
        http: http,
      ).timeout(timeout);
    } on WyrmException catch (e) {
      // A gateway that answers, but not with what ADR 0050 decision 10
      // says: no policy is taken from it, and the log names the field.
      if (e.status == StatusCode.of(Status.invalidMessage)) {
        _log.warning('GET ${gateway.origin}/api/info: ${e.message}');
      }
      return null;
    } on Object {
      return null;
    } finally {
      http?.close(force: true);
    }
  }

  @override
  Future<GatewayProbe> probe(
    GatewayAddress gateway, {
    Duration timeout = const Duration(seconds: 5),
  }) async {
    final http = _client(timeout: timeout);
    if (http == null) {
      return probeOver(platformNet(null), gateway, timeout: timeout);
    }
    final watch = Stopwatch()..start();
    try {
      final req = await http
          .getUrl(gateway.uri.resolve('/api/me'))
          .timeout(timeout);
      // a gateway sends nobody on; Cloudflare Access does (ADR 0080)
      req.followRedirects = false;
      final res = await req.close().timeout(timeout - watch.elapsed);
      await res.drain<void>();
      final ms = watch.elapsedMilliseconds;
      if (accessAnswered(res.statusCode, res.headers)) {
        final token = trust?.call().access?.read(gateway.origin);
        return GatewayProbe.noAnswer(
          AnswerFault.access(token == null ? .token : .refused),
        );
      }
      // 401: a gateway, asking for a session. 200 cannot happen without one,
      // but it is a gateway too.
      return res.statusCode == HttpStatus.unauthorized ||
              res.statusCode == HttpStatus.ok
          ? GatewayProbe.answered(ms)
          : GatewayProbe.noAnswer(AnswerFault.http(res.statusCode));
    } on TimeoutException {
      return const GatewayProbe.noAnswer(AnswerFault.timedOut());
    } on HandshakeException {
      return const GatewayProbe.noAnswer(AnswerFault.untrusted());
    } on TlsException {
      return const GatewayProbe.noAnswer(AnswerFault.untrusted());
    } on SocketException catch (e) {
      final refused = e.osError?.errorCode == 61 || e.osError?.errorCode == 111;
      return GatewayProbe.noAnswer(
        refused
            ? AnswerFault.refusedAfter(watch.elapsedMilliseconds)
            : e.message.isEmpty
            ? const AnswerFault.noRoute()
            : AnswerFault.said(e.message),
      );
    } on HttpException catch (e) {
      // its `toString` holds the whole URL; its message does not
      return GatewayProbe.noAnswer(AnswerFault.said(e.message));
    } on Object catch (e) {
      _log.warning(
        'probe of $gateway: ${e.runtimeType}',
      );
      return GatewayProbe.noAnswer(AnswerFault.failed('${e.runtimeType}'));
    } finally {
      http.close(force: true);
    }
  }

  @override
  Future<bool> isSameGateway(
    WyrmSession session,
    GatewayIdentity me,
    GatewayAddress other, {
    required String ca,
    Duration timeout = const Duration(seconds: 2),
  }) async {
    final held = handoffOf(session)?.held;
    // the probe first: the session goes to a gateway, never to a page that
    // sends its caller on
    if (held == null || !(await probe(other, timeout: timeout)).answered) {
      return false;
    }
    final gw = WyrmGateway.resume(
      other.uri,
      held,
      http: _client(timeout: timeout),
    );
    try {
      final there = await gw.identity().timeout(timeout);
      return there.sub == me.sub &&
          there.site == me.site &&
          there.caFp?.toLowerCase() == ca &&
          gatewayOf(there.tunnel ?? '')?.origin == other.origin;
    } on Object {
      return false;
    } finally {
      gw.dispose();
    }
  }

  static final _log = Logger('wyrm.login');
}

final class _GatewaySession implements WyrmSession {
  _GatewaySession(this._gw, this._client, this.base);

  final WyrmGateway _gw;
  final ReconnectingClient _client;

  @override
  final GatewayAddress base;

  @override
  WyrmApi get api => _client;

  @override
  Stream<bool> get connection => _client.connection;

  @override
  Future<void> get ended => _client.ended;

  @override
  Future<GatewayIdentity> identity() => _gw.identity();

  @override
  Future<List<GatewayUser>> users() => _gw.users();

  @override
  Future<void> addUser(String name, String password, List<String> roles) =>
      _gw.addUser(name, password, roles);

  @override
  Future<void> removeUser(String name) => _gw.removeUser(name);

  @override
  Future<void> setUserRoles(String name, List<String> roles) =>
      _gw.setUserRoles(name, roles);

  @override
  Future<void> setUserPassword(String name, String password) =>
      _gw.setUserPassword(name, password);

  @override
  Future<void> setUserDisabled(String name, {required bool disabled}) =>
      _gw.setUserDisabled(name, disabled);

  @override
  Future<String> addDevice({
    required String site,
    required String user,
    required String name,
    required DevicePlatform platform,
    required DeviceAlg alg,
    required Uint8List publicKey,
    required Future<Uint8List> Function(Uint8List message) sign,
  }) => _gw.addDevice(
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
  }) => _gw.unlock(site: site, user: user, device: device, sign: sign);

  @override
  Future<void> confirmWithDevice({
    required WyrmException e,
    required String site,
    required String user,
    required String device,
    required Future<Uint8List> Function(Uint8List message) sign,
  }) => _gw.confirmWithDevice(
    e: e,
    site: site,
    user: user,
    device: device,
    sign: sign,
  );

  @override
  Future<void> confirmWithPassword(String password) =>
      _gw.confirmWithPassword(password);

  @override
  Future<List<GatewayDevice>> devices() => _gw.devices();

  @override
  Future<List<GatewayDevice>> userDevices(String name) => _gw.userDevices(name);

  @override
  Future<void> removeDevice(String id) => _gw.removeDevice(id);

  @override
  Future<void> signOutEverywhere() => _gw.signOutEverywhere();

  @override
  late final SignInCalls signIn = _GatewaySignIn(_gw);

  @override
  late final ViewerCalls viewers = _GatewayViewers(_gw);

  @override
  Future<void> close() async {
    await _client.close();
    _gw.dispose();
  }
}

final class _GatewayRoleless implements RolelessSession {
  _GatewayRoleless(this._gw, this.base);

  final WyrmGateway _gw;

  @override
  final GatewayAddress base;

  @override
  List<String> get groups => _gw.groups;

  @override
  Future<GatewayIdentity> identity() => _gw.identity();

  @override
  Future<String> askAccess(String message) => _gw.askAccess(message);

  @override
  Future<AccessAsk> accessAsk({Duration? wait, AccessAskState? have}) =>
      _gw.accessAsk(wait: wait, have: have);

  @override
  Future<WyrmSession> enter() async =>
      _GatewaySession(_gw, await _gw.client(), base);

  @override
  Future<void> close() async => _gw.dispose();
}

final class _GatewayViewers implements ViewerCalls {
  const _GatewayViewers(this._gw);

  final WyrmGateway _gw;

  @override
  Future<List<GatewayViewer>> list() => _gw.viewers();

  @override
  Future<ViewerRegistered> add({
    required String name,
    required List<String> names,
    required int port,
    required String csr,
  }) => _gw.addViewer(name: name, names: names, port: port, csr: csr);

  @override
  Future<void> setEnabled(String id, String name, {required bool enabled}) =>
      _gw.setViewerEnabled(id, enabled);

  @override
  Future<void> remove(String id, String name) => _gw.removeViewer(id);

  @override
  Future<GatewaySession> cut({
    required String project,
    required Iterable<String> keys,
    required bool write,
  }) => _gw.viewerSession(project: project, keys: keys, write: write);
}

final class _GatewaySignIn implements SignInCalls {
  const _GatewaySignIn(this._gw);

  final WyrmGateway _gw;

  @override
  Future<SignInSettings> settings() => _gw.signInSettings();

  @override
  Future<void> addMethod(SignInMethodRecord method, {String? secret}) =>
      _gw.addSignInMethod(method, secret: secret);

  @override
  Future<void> editMethod(SignInMethodRecord method, {String? secret}) =>
      _gw.editSignInMethod(method, secret: secret);

  @override
  Future<void> removeMethod(String id) => _gw.removeSignInMethod(id);

  @override
  Future<SignInTestResult> testMethod(
    String id, {
    String? user,
    String? password,
  }) => _gw.testSignInMethod(id, user: user, password: password);

  @override
  Future<SsoStarted> ssoStart(
    String id, {
    required SsoPurpose purpose,
    required Uri returnTo,
    required String challenge,
  }) => _gw.ssoStartAs(
    id,
    purpose: purpose,
    returnTo: returnTo.toString(),
    challenge: challenge,
  );

  @override
  Future<SsoTest> ssoTestResult({
    required String attempt,
    required String code,
    required String verifier,
  }) => _gw.ssoTestResult(attempt: attempt, code: code, verifier: verifier);

  @override
  Future<void> ssoConfirm({
    required String attempt,
    required String code,
    required String verifier,
  }) => _gw.ssoConfirm(attempt: attempt, code: code, verifier: verifier);

  @override
  Future<void> setLocalMode(LocalMode? mode) => _gw.setLocalMode(mode);

  @override
  Future<List<AccessRequest>> requests() => _gw.accessRequests();

  @override
  Future<void> give(
    String id,
    String role, {
    required String user,
    int? until,
  }) => _gw.giveAccess(id, role, until: until);

  @override
  Future<void> decline(String id) => _gw.declineAccess(id);

  @override
  Future<GatewayUserDetail> user(String name) => _gw.userDetail(name);

  @override
  Future<void> addHandRole(String name, String role, {int? until}) =>
      _gw.addHandRole(name, role, until: until);

  @override
  Future<void> dropHandRole(String name, String role) =>
      _gw.dropHandRole(name, role);

  @override
  Future<void> signOutUser(String name) => _gw.signOutUser(name);
}

/// Why a log-in ended that threw [thrown], no refusal of the gateway's: the
/// HTTP status in place of a WebSocket, else the type alone (what it says of
/// itself may hold the URL it was asked on, with its ticket).
AnswerFault thrownFault(Object thrown) => switch (thrown) {
  WebSocketException(httpStatusCode: final code?) => AnswerFault.http(code),
  _ => AnswerFault.failed('${thrown.runtimeType}'),
};

/// One part of the gateway field as a URL; null when it is no `http`/`https`
/// URL with a host. A part without a scheme gets `https://`, and `http://`
/// on this computer: a gateway serves plain HTTP on loopback alone.
Uri? _urlOf(String part) {
  final typed = part.contains('://');
  final url = Uri.tryParse(typed ? part : 'https://$part');
  if (url == null ||
      url.host.isEmpty ||
      !(url.isScheme('http') || url.isScheme('https'))) {
    return null;
  }
  return typed || !_isLoopback(url.host) ? url : Uri.tryParse('http://$part');
}

bool _isLoopback(String host) =>
    host == 'localhost' ||
    host.endsWith('.localhost') ||
    (IpLiteral.tryParse(host)?.isLoopback ?? false);

/// The parts of the gateway field, trimmed, none empty.
Iterable<String> _partsOf(String text) =>
    text.split(',').map((p) => p.trim()).where((p) => p.isNotEmpty);

/// Splits the gateway field into addresses: one, or several separated by
/// commas for a site with a standby broker (ADR 0036). A part without a
/// scheme gets `https://`, on this computer `http://`. A part that is no
/// URL, or that holds `user:password@` ([gatewayProblemOf] says so), gives
/// no address.
List<GatewayAddress> parseGateways(String text) => [
  for (final part in _partsOf(text))
    if (_urlOf(part) case final u? when u.userInfo.isEmpty) GatewayAddress._(u),
];

/// What is wrong with the gateway field [text]; null when every part is an
/// address.
GatewayFieldProblem? gatewayProblemOf(String? text) {
  final parts = _partsOf(text ?? '').toList();
  if (parts.isEmpty) {
    return GatewayFieldProblem.empty;
  }
  final urls = [for (final p in parts) _urlOf(p)];
  if (urls.any((u) => u?.userInfo.isNotEmpty ?? false)) {
    return GatewayFieldProblem.credentials;
  }
  return urls.contains(null) ? GatewayFieldProblem.invalid : null;
}

/// `user:password@` (or `user@`) of one part of the gateway field, with or
/// without its scheme: as `Uri` reads it, up to the last `@` before the
/// path, the query or the fragment (a password may hold `@` and spaces).
final _fieldUserInfo = RegExp(
  r'^(\s*(?:[A-Za-z][A-Za-z0-9+.-]*://)?)[^/?#]*@',
);

/// The gateway field [text] without the `user:password@` of any part: an
/// older file is read with this. Every part keeps its place; a part
/// without credentials stays as it was typed. A field typed now is kept
/// only when it holds no credentials at all ([gatewayProblemOf]).
String gatewayFieldWithoutCredentials(String text) => [
  for (final part in text.split(','))
    part.replaceFirstMapped(
      _fieldUserInfo,
      (m) => m.group(1)!,
    ),
].join(',');
