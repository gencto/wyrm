import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/answer_fault.dart';
import 'package:models/error_hint.dart';
import 'package:models/error_kind.dart';
import 'package:models/grant.dart';
import 'package:models/login_failure.dart';
import 'package:wyrm_client/wyrm_client.dart' hide Grant;

import '../../../wyrm/failures.dart';
import '../../../wyrm/session.dart';
import '../../app_state.dart';
import '../../common/action.dart';
import '../../session/models/session_state.dart';
import '../../site/models/site_state.dart';
import 'probe_gateway_action.dart';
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

    // 1. Reaching: the first gateway that answers a probe; the others are
    //    tried by `loginAny` in their turn too.
    dispatchSync(SetLoginProgressAction());
    final probes = <String, int>{};
    GatewayProbe? last;
    for (final g in gateways) {
      last = await deps.login.probe(g);
      probes[gatewayKey(g)] = last.ms ?? -1;
      if (last.answered) {
        break;
      }
    }
    if (last != null && !last.answered) {
      dispatchSync(
        SetLoginProgressAction(
          failure: LoginFailure.unreachable,
          reason: last.why,
          probes: probes,
        ),
      );
      throw StudioException.hinted(
        ErrorKind.reach,
        ErrorHint.noAnswer(last.why ?? const AnswerFault.timedOut()),
        call: const .deed(.logIn),
        thing: gateways.first.text,
      ).withDialog(false);
    }

    // 2. Checking the user and the password. A device key of this user here
    // is named, so the gateway notes it saw the password (ADR 0050
    // decision 6: `password_due` clears without a new key).
    dispatchSync(SetLoginProgressAction(step: 1, probes: probes));
    final record = await deps.deviceRecords.read(gateways.first.origin, user);
    final WyrmSession session;
    try {
      session = await deps.login.open(
        gateways,
        user: user,
        password: password,
        device: record.usable ? record.deviceId : null,
      );
    } on WyrmException catch (e) {
      final wrong = e.status == StatusCode.of(Status.permissionDenied);
      dispatchSync(
        SetLoginProgressAction(
          step: 1,
          failure: wrong ? LoginFailure.wrong : LoginFailure.unreachable,
          reason: AnswerFault.said(e.message),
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

    // 3. Reading the role and the sites.
    dispatchSync(SetLoginProgressAction(step: 2));
    final opened = await openedSession(this, session, user, gateways.first);
    return opened.copyWith(
      login: opened.login.copyWith(
        password: null,
        step: 0,
        failure: null,
        reason: null,
        recent: remembered(state.login.recent, login.gateway!),
        // The welcome's preload starts from its first step.
        preload: 0,
        preloadLate: const IListConst([]),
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
  await a.deps.attach(session);
  // The idle lock's clock starts with the session (ADR 0050 §1.4).
  a.deps.idleLock.arm(Duration(minutes: a.state.device.lockAfter));
  final subject = me.sub.isEmpty ? user : me.sub;
  return a.state.copyWith(
    session: SessionState(token: subject),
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
      groups: me.groups.lock,
    ),
  );
}

/// [gateway] in front of [recent], once, and at most five: the gateways that
/// logged in, newest first (docs/design/specs/login.md §6).
IList<String> remembered(IList<String> recent, String gateway) {
  final g = gateway.trim();
  return [g, ...recent.where((r) => r != g)].take(5).toIList();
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
