import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:material_ui/material_ui.dart';
import 'package:ui/indicators/app_icon.dart';
import 'package:ui/models/value_changed.dart';
import 'package:ui/pages/log_in_data.dart';
import 'package:ui/pages/log_in_screen.dart';

// The data of board *SignIn* (design canvas, company-signin.md §1) and
// its stages *SignInWaiting*, *SignInSsoOnly*, *SignInLdapDown*,
// *SignInIdpDown*, *SignInNoRole*, *SignInAsked* and *SignInWelcome*, as
// the typed values `LogInScreen` words.

/// The stages of the board, as its `stage` prop names them.
enum SignInStage {
  methods,
  waiting,
  ssoOnly,
  ldapDown,
  idpDown,
  noRole,
  asked,
  welcome,
}

void _none(Object? _) {}

FieldVm<String?> _field(String? v) => FieldVm(value: v, onChanged: _none);

const _entra = 'Microsoft Entra ID';

/// What a frame's controls report, for a test that presses them.
final class SignInTaps {
  final sso = <String>[];
  final kinds = <String?>[];
  final asked = <String>[];
  var cancelled = 0;
  var reopened = 0;
  var signedOut = 0;
  var logIns = 0;
}

/// The company sign-in of [stage]; [localOpen] is the form opened by the
/// link of `SignInSsoOnly`, [local] the kind chosen in the switch.
SignInData signInData(
  SignInStage stage, {
  bool localOpen = false,
  bool local = false,
  LocalAccounts accounts = LocalAccounts.adminsOnly,
  PasswordRefusal? refusal,
  List<String> newer = const [],
}) {
  final ssoOnly = stage == SignInStage.ssoOnly;
  return SignInData(
    site: 'plant',
    sso: [
      SsoMethodData(
        id: 'entra',
        label: _entra,
        icon: AppIcon.markMicrosoft,
        problem: stage == SignInStage.idpDown ? SsoProblem.idpDown : null,
      ),
    ].lock,
    directories: ssoOnly
        ? const IListConst([])
        : [const DirectoryData(id: 'corp', label: 'CORP')].lock,
    local: accounts,
    directory: ssoOnly || local ? null : 'corp',
    localOpen: ssoOnly ? localOpen : local,
    refusal:
        refusal ??
        (stage == SignInStage.ldapDown
            ? const DirectoryDown(label: 'CORP', seconds: 5)
            : null),
    newer: newer.lock,
  );
}

/// One stage of the log-in page of a gateway with company sign-in.
Widget signIn({
  SignInStage stage = SignInStage.methods,
  bool localOpen = false,
  bool local = false,
  bool wrong = false,
  LocalAccounts accounts = LocalAccounts.adminsOnly,
  PasswordRefusal? refusal,
  NoRoleData? noRole,
  SignInData? data,
  SignInTaps? taps,
  UnlockData? unlock,
  OfferData? offer,
  BrokerData broker = const BrokerData(
    text: 'https://plant.corp.example:8446',
    name: 'plant',
    host: 'plant.corp.example:8446',
    state: BrokerState.answered,
    ms: 12,
    current: true,
  ),
}) {
  final asked = stage == SignInStage.asked;
  return LogInScreen(
    vm: LogInScreenVm(
      stage: LogInStage.signIn,
      broker: broker,
      gateway: _field('https://plant.corp.example:8446'),
      user: _field(local || localOpen ? 'admin' : 'olena.k'),
      password: _field('correct-horse'),
      remember: const FieldVm(value: true, onChanged: _none),
      reEnable: const FieldVm(value: false, onChanged: _none),
      version: '1.0',
      fieldLabel: 'plant',
      standby: _field(null),
      wrong: wrong,
      tls: const TlsNote.certificate('plant'),
      signIn:
          data ??
          signInData(
            stage,
            localOpen: localOpen,
            local: local,
            accounts: accounts,
            refusal: refusal,
          ),
      unlock: unlock,
      offer: offer,
      ssoWait: stage == SignInStage.waiting
          ? const SsoWaitData(
              label: _entra,
              site: 'plant',
              step: SsoWaitStep.provider,
            )
          : null,
      noRole:
          noRole ??
          (stage == SignInStage.noRole || asked
              ? NoRoleData(
                  site: 'plant',
                  account: 'olena.k@corp.example',
                  method: _entra,
                  groups: ['All-Staff', 'OT-Viewers-Lviv'].lock,
                  stage: asked ? NoRoleStage.asked : NoRoleStage.ask,
                  askedAt: asked ? DateTime(2026, 12, 7, 5, 22) : null,
                )
              : null),
      welcome: stage == SignInStage.welcome
          ? const WelcomeData(
              user: 'olena.k',
              site: 'plant',
              otherSites: [],
              role: 'engineer',
              links: 12,
              step: 0,
              late: {},
              via: _entra,
              groupRoles: ['engineer'],
              handRoles: [
                WelcomeHandRole(role: 'operator-line2', by: 'user:admin'),
              ],
            )
          : null,
    ),
    onLogIn: () => taps?.logIns++,
    onGateway: _none,
    onChange: () {},
    onLookAgain: () {},
    onPick: _none,
    onProbe: () {},
    onOfferUse: () {},
    onOfferNotNow: () {},
    onOfferDontAsk: () {},
    onUsePassword: () {},
    onAnotherAccount: () {},
    onSso: (id) => taps?.sso.add(id),
    onKind: (id) => taps?.kinds.add(id),
    onSsoAgain: () => taps?.reopened++,
    onSsoCancel: () => taps?.cancelled++,
    onAskAccess: (m) => taps?.asked.add(m),
    onKeepAccess: (_) {},
    onForgetAccess: () {},
    onSignOut: () => taps?.signedOut++,
  );
}
