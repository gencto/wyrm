import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/answer_fault.dart';
import 'package:models/error_hint.dart';
import 'package:models/error_kind.dart';
import 'package:models/grant.dart';
import 'package:models/known_broker.dart';
import 'package:models/login_failure.dart';
import 'package:models/sign_in_method_kind.dart';
import 'package:storage/storage.dart';
import 'package:wyrm_client/wyrm_client.dart' hide Grant;

import '../../../wyrm/answers.dart';
import '../../../wyrm/broker_addresses.dart';
import '../../../wyrm/device_keys.dart';
import '../../../wyrm/failures.dart';
import '../../../wyrm/log_in_page.dart';
import '../../../wyrm/session.dart';
import '../../../wyrm/sign_in.dart';
import '../../../wyrm/sso.dart';
import '../../app_state.dart';
import '../../common/action.dart';
import '../../site/actions/restore_answers_action.dart';
import '../../site/models/site_state.dart';
import '../../sso_attempt/models/sso_attempt_state.dart';
import '../models/login_state.dart';
import 'set_login_progress_action.dart';

/// Logs in to a WYRM user gateway (docs/studio.md §5.1).
///
/// 0. A timed probe of each gateway until one answers (`Reaching`); none →
///    [LoginFailure.unreachable]. `login.step` follows the three steps the
///    page shows (docs/design/specs/login.md §5).
/// 1. `WyrmGateway.loginAny` on the typed gateway URL(s) — several, comma
///    separated, for a site with a standby broker (ADR 0036).
/// 2. `/api/me` → who the user is on which site, into `site`.
/// 3. The reconnecting client becomes `deps.wyrm` for every later call.
/// 4. `session.token` is written last; the auth guard reacts to it and leaves
///    the log-in page by itself, so no navigation is dispatched here.
///
/// The password leaves the login slice in the same reduce that writes the
/// token: a state where the user is logged in and the form still holds the
/// password is one no screen should observe. The gateway URL and the user
/// stay, so the next log-in starts from them.
///
/// Waiting, not blocking: the log-in page shows its own progress (the busy
/// button and the three steps, docs/design/specs/login.md §3.6–3.7), which
/// the modal barrier would blur over.
class LogInAction extends Action with WaitingAction {
  @override
  Future<AppState> reduce() async {
    final gateways = parseGateways(login.gateway ?? '');
    final user = (login.user ?? '').trim();
    final password = login.password ?? '';
    // An empty or malformed field is the form's to say, under the field
    // (docs/design/specs/errors.md §2: validation is inline, never a
    // dialog). The page validates before it dispatches; a dispatch that
    // comes without that changes nothing. A field with any part that is no
    // address, or that holds `user:password@`, is not logged in with: its
    // text would go to the recent gateways as it was typed.
    if (gateways.isEmpty ||
        gatewayProblemOf(login.gateway) != null ||
        user.isEmpty ||
        password.isEmpty) {
      return state;
    }

    // 1. Reaching: the best address of the broker that answers a probe goes
    //    first; the others stay for `loginAny` and for a later reconnect.
    dispatchSync(SetLoginProgressAction());
    final probe = BrokerProbe(
      deps.login,
      brokerAddresses(login.gateway!, login.known),
    );
    await probe.first;
    if (probe.best == null) {
      final why = probe.found[gateways.first.origin]?.why;
      dispatchSync(
        SetLoginProgressAction(
          failure: LoginFailure.unreachable,
          reason: why,
          found: probe.found,
        ),
      );
      throw StudioException.hinted(
        ErrorKind.reach,
        ErrorHint.noAnswer(why ?? const AnswerFault.timedOut()),
        call: const .deed(.logIn),
        thing: gateways.first.text,
      ).withDialog(false);
    }

    // 2. Checking the user and the password. A device key of this user here
    // is named, so the gateway notes it saw the password (ADR 0050
    // decision 6: `password_due` clears without a new key).
    dispatchSync(SetLoginProgressAction(step: 1, found: {...probe.found}));
    final record = await deps.deviceRecords.read(gateways.first.origin, user);
    // The switch's choice (ADR 0060): `local`, or an LDAP method's id;
    // none on a gateway without company sign-in, which picks by the name.
    final method = signInMethodFor(this);
    final SignedIn signedIn;
    try {
      signedIn = await deps.login.open(
        probe.order,
        user: user,
        password: password,
        device: record.usable ? record.deviceId : null,
        method: method,
      );
    } on WyrmException catch (e) {
      final refused = LoginRefused.of(e);
      dispatchSync(
        SetLoginProgressAction(
          step: 1,
          failure: refused.failure,
          reason: AnswerFault.said(e.message),
          facts: refused.facts,
        ),
      );
      // The page shows both inline (spec §5), so no dialog.
      throw StudioException.refused(
        e,
        call: const .deed(.logIn),
        thing: gateways.first.text,
      ).withDialog(false);
    } on Object catch (e) {
      dispatchSync(
        SetLoginProgressAction(
          step: 1,
          failure: LoginFailure.unreachable,
          reason: AnswerFault.failed('${e.runtimeType}'),
        ),
      );
      throw _unreachable(e, gateways.first).withDialog(false);
    }

    // 3. Reading the role and the sites; an account without a role stays
    // on the page with its session (company-signin.md §1, `SignInNoRole`).
    dispatchSync(SetLoginProgressAction(step: 2));
    final opened = await signedInState(
      this,
      signedIn,
      user: user,
      gateway: gateways.first,
      method: method ?? localMethod,
    );
    return opened.copyWith(
      login: opened.login.copyWith(
        password: null,
        step: 0,
        failure: null,
        reason: null,
        refusal: null,
        recent: remembered(opened.login.recent, login.gateway!),
        // The welcome's preload starts from its first step.
        preload: 0,
        preloadLate: const IListConst([]),
      ),
    );
  }
}

/// The method a password log-in names: the switch's choice while the
/// gateway still offers it, else the one used last on this gateway, else
/// the first directory (the board `SignIn` opens on it); null when the
/// gateway offers no company directory.
String? signInMethodFor(Action a) => signInKindOf(a.state);

/// [signInMethodFor] of [state]: also the kind the log-in page shows as
/// chosen, so the form and the request never name two methods. `local` is
/// no choice where the gateway turned local accounts off.
String? signInKindOf(AppState state) {
  final ldap = [
    for (final m in state.session.signInMethods)
      if (m.kind == SignInMethodKind.ldap) m.id,
  ];
  if (ldap.isEmpty) {
    return null;
  }
  final local = state.session.localMode != LocalAccess.off;
  bool offered(String? id) => (id == localMethod && local) || ldap.contains(id);
  final origin = parseGateways(state.login.gateway ?? '').firstOrNull?.origin;
  final last = origin == null ? null : state.session.lastKind[origin];
  return [state.login.method, last].where(offered).firstOrNull ?? ldap.first;
}

/// The state after a sign-in by password or by the browser: with a role,
/// as [openedSession]; without one, the session is kept aside
/// (`deps.roleless`) and `session.noRole` shows the no-role screen. Both
/// remember [method] as the kind of account last used on the broker, by its
/// main gateway.
Future<AppState> signedInState(
  Action a,
  SignedIn signedIn, {
  required String user,
  required GatewayAddress gateway,
  required String method,
}) async {
  final main = parseGateways(a.login.gateway ?? '').firstOrNull ?? gateway;
  final lastKind = a.state.session.lastKind.add(main.origin, method);
  switch (signedIn) {
    case SignedInSession(:final session):
      final opened = await openedSession(a, session, user, gateway);
      return opened.copyWith.session(lastKind: lastKind);
    case SignedInNoRole(:final session):
      // A browser sign-in does not know the name until the gateway says
      // it; a gateway that does not leaves the card without one.
      var name = user;
      if (name.isEmpty) {
        try {
          name = (await session.identity()).sub.replaceFirst('user:', '');
        } on Object {
          // The card shows the method and the groups.
        }
      }
      await a.deps.endSso();
      await a.deps.keepRoleless(session);
      return a.state.copyWith(
        ssoAttempt: const SsoAttemptState(),
        session: a.state.session.copyWith(
          token: null,
          noRole: true,
          account: name.isEmpty ? null : name,
          accountMethod: method,
          groups: session.groups.lock,
          access: null,
          accessFailed: false,
          lastKind: lastKind,
        ),
      );
  }
}

/// The rest of a log-in, by password or by device key: `/api/me` into
/// `site`, the session as `deps.wyrm`, and the token written last (the auth
/// guard reacts to it).
Future<AppState> openedSession(
  Action a,
  WyrmSession session,
  String user,
  GatewayAddress gateway,
) async {
  final GatewayIdentity me;
  try {
    me = await session.identity();
  } on Object catch (e) {
    await session.close();
    throw switch (e) {
      final WyrmException w => StudioException.refused(
        w,
        call: const .deed(.readMe),
        thing: gateway.text,
      ),
      _ => StudioException.hinted(
        ErrorKind.reach,
        ErrorHint.noAnswer(AnswerFault.failed('${e.runtimeType}')),
        call: const .deed(.readMe),
        thing: gateway.text,
      ),
    };
  }
  // One sign-in opens a session: a browser that still waits for another
  // one is not waited for any more.
  await a.deps.endSso();
  await a.deps.attach(session);
  // The idle lock's clock starts with the session (ADR 0050 §1.4).
  a.deps.idleLock.arm(Duration(minutes: a.state.device.lockAfter));
  final subject = me.sub.isEmpty ? user : me.sub;
  await a.deps.dropRoleless();
  // The answers kept for this user on this gateway (offline.md §3): the
  // gateway is known by the CA pinned for its origin, which this
  // connection trusted alone, never by what the gateway says of itself;
  // without a pin they stay in memory.
  await a.deps.answerCache.open(
    answerIdOf(
      pinnedCaCodeOf(session.base.uri, a.state.discovery.pins),
      subject,
    ),
  );
  final proven = await _provenTunnel(a, session, me, user);
  if (proven) {
    await _moveKey(
      a,
      from: _otherAddress(a.state.login, session.base, me.tunnel),
      user: user.isEmpty ? userNameOf(subject) : user,
    );
  }
  final opened = a.state.copyWith(
    ssoAttempt: const SsoAttemptState(),
    login: learned(
      a.state.login,
      session.base,
      me,
      at: nowS(),
      proven: proven,
    ),
    // what the log-in page read of the gateway (its sign-in methods, the
    // kinds of account used last) stays; an account without a role has one
    session: a.state.session.copyWith(
      token: subject,
      noRole: false,
      account: null,
      accountMethod: null,
      groups: const IListConst([]),
      access: null,
      accessFailed: false,
    ),
    site: SiteState(
      gateway: session.base,
      user: subject,
      name: me.site,
      role: me.roles.isEmpty ? me.max.wire : me.roles.join(', '),
      // `max` and the grants together, as `/api/me` decoded them: a level
      // that is no `Perm` refused the whole answer above
      max: me.max,
      connected: true,
      grants: [for (final g in me.grants) Grant(key: g.k, level: g.p)].lock,
      source: me.sourceLabel ?? me.source,
      method: me.source ?? localMethod,
      groups: me.groups.lock,
      groupRoles: me.groupRoles.lock,
      handRoles: me.byHand.lock,
      // what the grants reach, by the gateway's own check (ADR 0062)
      reach: me.reach,
      admin: me.admin,
      attrs: me.attrs.lock,
      attrsAt: me.attrsAt,
      attrsState: me.attrsState,
    ),
  );
  return RestoreAnswersAction.applied(a.deps, opened, me.site);
}

/// [gateway] in front of [recent], and at most five: the brokers that logged
/// in, newest first (docs/design/specs/login.md §6). A broker is there once:
/// one with the same main gateway is replaced, its standby with it.
IList<String> remembered(IList<String> recent, String gateway) {
  final g = gateway.trim();
  final main = parseGateways(g).firstOrNull?.origin;
  return [
    g,
    for (final r in recent)
      if (r != g && parseGateways(r).firstOrNull?.origin != main) r,
  ].take(5).toIList();
}

/// [login] with what the session on [base] said of the broker in the field
/// ([me]): its site and its address behind Cloudflare Tunnel (ADR 0080,
/// amendment 2026-12-27). Only a session teaches it, and only one on an
/// address this broker is already known by: what a stranger's gateway
/// claims never joins a broker's card. An entry of [LoginState.recent] that
/// was this tunnel address goes once it is [proven] to be the same broker: a
/// gateway may name an address that is another's.
LoginState learned(
  LoginState login,
  GatewayAddress base,
  GatewayIdentity me, {
  required int at,
  required bool proven,
}) {
  final field = login.gateway ?? '';
  final main = parseGateways(field).firstOrNull;
  final ours = brokerAddresses(
    field,
    login.known,
  ).any((g) => g.origin == base.origin);
  if (main == null || !ours || onWeb) {
    return login;
  }
  final before = login.known[main.origin]?.tunnel;
  final tunnel =
      _tunnelOf(me.tunnel) ?? (before == base.origin ? before : null);
  bool same(String? origin) =>
      proven && origin == tunnel && origin != main.origin;
  return login.copyWith(
    recent: login.recent
        .where((r) => !same(parseGateways(r).firstOrNull?.origin))
        .toIList(),
    known: login.known
        .removeWhere((origin, _) => same(origin))
        .add(
          main.origin,
          KnownBroker(
            site: me.site,
            tunnel: tunnel,
            proven: proven && tunnel != null,
            at: at,
          ),
        ),
  );
}

/// The tunnel's address that [me] names is this broker's for certain: proven
/// before, or the session of the [user] typed (empty after a company
/// sign-in), opened on the main gateway, is good there too, and the gateway
/// there has the CA pinned for the main one. Without a pin nothing is proven.
Future<bool> _provenTunnel(
  Action a,
  WyrmSession session,
  GatewayIdentity me,
  String user,
) async {
  final login = a.state.login;
  final main = parseGateways(login.gateway ?? '').firstOrNull?.origin;
  final before = main == null ? null : login.known[main];
  final told = _tunnelOf(me.tunnel);
  if (before != null &&
      before.proven &&
      before.tunnel == (told ?? session.base.origin)) {
    return true;
  }
  final other = gatewayOf(told ?? '');
  final pin = a.state.discovery.pins[session.base.origin];
  if (onWeb || other == null || pin == null || session.base.origin != main) {
    return false;
  }
  String name(String of) => userNameOf(of).toLowerCase();
  return (user.isEmpty || name(user) == name(me.sub)) &&
      await a.deps.login.isSameGateway(session, me, other, ca: pin.code);
}

/// The origin in [told], or null when it is no `https` address.
String? _tunnelOf(String? told) => switch (parseGateways(told ?? '')) {
  [final g] when g.uri.isScheme('https') => g.origin,
  _ => null,
};

/// The other address the broker in the field was used by before Studio knew
/// they are one: its tunnel's, when the session is on the main gateway.
String? _otherAddress(LoginState login, GatewayAddress base, String? told) {
  final main = parseGateways(login.gateway ?? '').firstOrNull?.origin;
  final tunnel = _tunnelOf(told);
  return main == base.origin && tunnel != main ? tunnel : null;
}

/// The device key [user] made at the address [from] serves the broker in
/// the field from now on, unless it has one: the gateway takes a signature
/// for either of its addresses (ADR 0080), so one key does for both.
Future<void> _moveKey(
  Action a, {
  required String? from,
  required String user,
}) async {
  final main = parseGateways(a.login.gateway ?? '').firstOrNull?.origin;
  if (from == null || main == null) {
    return;
  }
  final records = a.deps.deviceRecords;
  final record = await records.read(from, user);
  if (record.usable && !(await records.read(main, user)).usable) {
    await records.write(main, user, record);
    await records.write(from, user, const DeviceRecord());
  }
}

/// The log-in threw something that is no refusal of the gateway's
/// ([thrown]): a `reach` error that names its type only (what it says of
/// itself may hold the URL it was asked on). The page shows it itself
/// (login.md §5), so it opens no dialog.
StudioException _unreachable(Object thrown, GatewayAddress gateway) =>
    StudioException.hinted(
      ErrorKind.reach,
      ErrorHint.noAnswer(AnswerFault.failed('${thrown.runtimeType}')),
      call: const .deed(.logIn),
      thing: gateway.text,
    );
