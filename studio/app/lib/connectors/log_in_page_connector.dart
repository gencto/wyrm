import 'package:async_redux/async_redux.dart';
import 'package:auto_route/auto_route.dart';
import 'package:business/redux/app_state.dart';
import 'package:business/redux/clock/actions/tick_clock_action.dart';
import 'package:business/redux/device/actions/accept_offer_action.dart';
import 'package:business/redux/device/actions/decline_offer_action.dart';
import 'package:business/redux/device/actions/forget_account_action.dart';
import 'package:business/redux/device/actions/set_re_enable_action.dart';
import 'package:business/redux/device/actions/unlock_with_device_action.dart';
import 'package:business/redux/device/actions/use_password_action.dart';
import 'package:business/redux/discovery/actions/choose_found_gateway_action.dart';
import 'package:business/redux/discovery/actions/confirm_trust_action.dart';
import 'package:business/redux/discovery/actions/find_gateways_action.dart';
import 'package:business/redux/discovery/actions/probe_typed_range_action.dart';
import 'package:business/redux/discovery/actions/set_range_action.dart';
import 'package:business/redux/discovery/actions/set_range_port_action.dart';
import 'package:business/redux/discovery/actions/set_trust_pending_action.dart';
import 'package:business/redux/discovery/actions/toggle_discovery_action.dart';
import 'package:business/redux/login/actions/forget_access_token_action.dart';
import 'package:business/redux/login/actions/keep_access_token_action.dart';
import 'package:business/redux/login/actions/open_log_in_action.dart';
import 'package:business/redux/login/actions/pick_recent_gateway_action.dart';
import 'package:business/redux/login/actions/probe_gateway_action.dart';
import 'package:business/redux/login/actions/set_main_gateway_action.dart';
import 'package:business/redux/login/actions/set_method_action.dart';
import 'package:business/redux/login/actions/set_password_action.dart';
import 'package:business/redux/login/actions/set_remember_action.dart';
import 'package:business/redux/login/actions/set_standby_gateway_action.dart';
import 'package:business/redux/login/actions/set_user_action.dart';
import 'package:business/redux/login/actions/sign_in_action.dart';
import 'package:business/redux/login/actions/use_standby_action.dart';
import 'package:business/redux/session/actions/ask_access_action.dart';
import 'package:business/redux/session/actions/leave_no_role_action.dart';
import 'package:business/redux/sso_attempt/actions/cancel_sso_action.dart';
import 'package:business/redux/sso_attempt/actions/finish_sso_action.dart';
import 'package:business/redux/sso_attempt/actions/open_sso_again_action.dart';
import 'package:business/redux/sso_attempt/actions/start_sso_action.dart';
import 'package:business/wyrm/device_keys.dart';
import 'package:business/wyrm/sso.dart' show localMethod;
import 'package:material_ui/material_ui.dart';
import 'package:ui/alerts/access_token_card.dart';
import 'package:ui/models/value_changed.dart';
import 'package:ui/pages/log_in_screen.dart';

import '../common/every.dart';
import '../common/studio_version.dart';
import '../common/validators.dart';
import '../common/window.dart';
import '../mappers/log_in_mappers.dart';
import '../mappers/sign_in_mappers.dart';
import '../navigation/enter_studio_action.dart';
import '../navigation/open_network_settings_action.dart';

/// The log-in page (docs/design/specs/login.md, unlock-discover.md): it
/// reads selectors, maps the domain through `app/lib/mappers/`, passes
/// typed values (`LogInScreen` words them) and starts one action per
/// intent. They leave for Studio through `EnterStudioAction`.
@RoutePage()
class LogInPageConnector extends StatelessWidget {
  const LogInPageConnector({super.key});

  @override
  Widget build(BuildContext context) => StoreConnector<AppState, _Vm>(
    debug: this,
    vm: () => _Factory(this),
    // §6: the gateway in the field is probed as the page opens, and the
    // device unlock of its user is read (unlock-discover.md §2).
    onInit: (store) => store.dispatch(OpenLogInAction()),
    onDidChange: (_, _, vm) => vm.arrived ? vm.onArrived() : null,
    // A found gateway's `seen 3 s ago` moves on once a second while the
    // search is open, and a request for access grows old (`clock.now`).
    builder: (context, vm) => Every(
      period: const Duration(seconds: 1),
      enabled: vm.screen.discover != null || vm.screen.noRole != null,
      onTick: vm.onTick,
      child: LogInScreen(
        vm: vm.screen,
        onLogIn: vm.onLogIn,
        onGatewayLeave: vm.onGatewayLeave,
        onRecent: vm.onRecent,
        onUseStandby: vm.onUseStandby,
        onFind: vm.onFind,
        onLookAgain: vm.onLookAgain,
        onPick: vm.onPick,
        onProbe: vm.onProbe,
        onOpenSettings: vm.onOpenSettings,
        onTrust: vm.onTrust,
        onCancelTrust: vm.onCancelTrust,
        onOfferUse: vm.onOfferUse,
        onOfferNotNow: vm.onOfferNotNow,
        onOfferDontAsk: vm.onOfferDontAsk,
        onUnlock: vm.onUnlock,
        onAutoUnlock: vm.onAutoUnlock,
        onUsePassword: vm.onUsePassword,
        onAnotherAccount: vm.onAnotherAccount,
        onSso: vm.onSso,
        onKind: vm.onKind,
        onSsoAgain: vm.onSsoAgain,
        onSsoCancel: vm.onSsoCancel,
        onAskAccess: vm.onAskAccess,
        onSignOut: vm.onSignOut,
        onKeepAccess: vm.onKeepAccess,
        onForgetAccess: vm.onForgetAccess,
      ),
    ),
  );
}

/// Factory that creates a view-model for the StoreConnector.
class _Factory extends VmFactory<AppState, LogInPageConnector, _Vm>
    with Selectors {
  _Factory(super._connector);

  @override
  _Vm fromStore() {
    final busy = waiting.logIn;
    final field = login.field;
    final platform = hostPlatform();
    final settings = OpenNetworkSettingsAction.pageOf(platform) != null;
    FieldVm<T> edited<T>(T value, ReduxAction<AppState> Function(T) set) =>
        FieldVm(
          value: value,
          onChanged: (v) => dispatchSync(set(v)),
          enabled: !busy,
        );
    VoidCallback? unlock({bool auto = false}) => login.keyReady
        ? () => dispatch(EnterStudioAction(UnlockWithDeviceAction(auto: auto)))
        : null;
    return _Vm(
      screen: LogInScreenVm(
        window: windowBar(fullScreen: window.fullScreen),
        gateway: FieldVm(
          value: field.main,
          validator: gatewayValidator,
          onChanged: (v) => dispatchSync(SetMainGatewayAction(v)),
          enabled: !busy && !onWeb,
        ),
        standby: FieldVm(
          value: field.standby,
          validator: standbyGatewayValidator,
          onChanged: (v) => dispatchSync(SetStandbyGatewayAction(v)),
          enabled: !busy,
        ),
        user: edited(login.user, SetUserAction.new),
        // A gateway password has no shape rules here: the administrator who
        // made the user chose it, and the gateway is the one that checks it.
        password: edited(login.password, SetPasswordAction.new),
        remember: edited(login.remember, SetRememberAction.new),
        reEnable: edited(device.reEnable, SetReEnableAction.new),
        version: studioVersion,
        busy: busy,
        reach: login.fieldState.tone,
        note: login.fieldNote?.note,
        checking: waiting.probeGateway,
        recent: [for (final r in login.recentGateways) r.chip],
        fieldLabel: login.fieldLabel,
        step: login.step,
        wrong: login.failure == .wrong,
        unreachable: state.login.unreachable,
        tls: login.tlsLine?.note,
        standbyHost: field.standbyHost,
        welcome: welcomeDataOf(this),
        offer: offerDataOf(this, platform),
        unlock: unlockOf(this, platform),
        discover: discoverDataOf(
          this,
          platform,
          onRange: (v) => dispatchSync(SetRangeAction(v)),
          onPort: (v) => dispatchSync(SetRangePortAction(v)),
          settings: settings,
        ),
        trust: trustDataOf(this),
        signIn: signInDataOf(this),
        ssoWait: ssoWaitDataOf(this),
        noRole: noRoleDataOf(this),
        access: accessCardOf(this),
      ),
      onLogIn: () => dispatch(EnterStudioAction(SignInAction())),
      onGatewayLeave: () => dispatch(ProbeGatewayAction()),
      onRecent: (r) => dispatch(PickRecentGatewayAction(r)),
      onUseStandby: field.standbyUri == null
          ? null
          : () => dispatch(EnterStudioAction(UseStandbyAction())),
      onFind: busy || onWeb ? null : () => dispatch(ToggleDiscoveryAction()),
      onLookAgain: () => dispatch(FindGatewaysAction()),
      onPick: (site) => dispatch(ChooseFoundGatewayAction(site)),
      onProbe: () => dispatch(ProbeTypedRangeAction()),
      onOpenSettings: settings
          ? () => dispatch(OpenNetworkSettingsAction())
          : null,
      onTrust: discovery.trustPending == null
          ? null
          : () => dispatch(ConfirmTrustAction()),
      onCancelTrust: () => dispatchSync(SetTrustPendingAction(null)),
      onOfferUse: () => dispatch(EnterStudioAction(AcceptOfferAction())),
      onOfferNotNow: () => dispatch(EnterStudioAction(DeclineOfferAction())),
      onOfferDontAsk: () =>
          dispatch(EnterStudioAction(DeclineOfferAction(dontAsk: true))),
      onUnlock: unlock(),
      onAutoUnlock: unlock(auto: true),
      onUsePassword: () => dispatchSync(UsePasswordAction()),
      onAnotherAccount: () => dispatchSync(ForgetAccountAction()),
      onTick: () => dispatchSync(TickClockAction()),
      onSso: (id) => dispatch(StartSsoAction(id)),
      onKind: (id) => dispatchSync(SetMethodAction(id ?? localMethod)),
      onSsoAgain: ssoAttempt.url == null
          ? null
          : () => dispatch(OpenSsoAgainAction()),
      onSsoCancel: () => dispatch(CancelSsoAction()),
      onAskAccess: (m) => dispatch(AskAccessAction(m)),
      arrived:
          session.isAvailable &&
          device.stage != .offer &&
          login.preload == 0 &&
          !isWaiting([FinishSsoAction, EnterStudioAction]) &&
          !isFailed(EnterStudioAction),
      onArrived: () => dispatch(EnterStudioAction.arrived()),
      onSignOut: () => dispatch(LeaveNoRoleAction()),
      onKeepAccess: (t) =>
          dispatch(KeepAccessTokenAction(id: t.id, secret: t.secret)),
      onForgetAccess: () => dispatch(ForgetAccessTokenAction()),
    );
  }
}

/// What the page draws ([screen], compared), whether its optional controls
/// react (compared), and what it starts (not).
class _Vm extends Vm {
  _Vm({
    required this.screen,
    required this.onLogIn,
    required this.onGatewayLeave,
    required this.onRecent,
    required this.onUseStandby,
    required this.onFind,
    required this.onLookAgain,
    required this.onPick,
    required this.onProbe,
    required this.onOpenSettings,
    required this.onTrust,
    required this.onCancelTrust,
    required this.onOfferUse,
    required this.onOfferNotNow,
    required this.onOfferDontAsk,
    required this.onUnlock,
    required this.onAutoUnlock,
    required this.onUsePassword,
    required this.onAnotherAccount,
    required this.onTick,
    required this.onSso,
    required this.onKind,
    required this.onSsoAgain,
    required this.onSsoCancel,
    required this.onAskAccess,
    required this.onSignOut,
    required this.onKeepAccess,
    required this.onForgetAccess,
    required this.arrived,
    required this.onArrived,
  }) : super(
         equals: [
           screen,
           onUseStandby != null,
           onFind != null,
           onOpenSettings != null,
           onTrust != null,
           onUnlock != null,
           onAutoUnlock != null,
           onSsoAgain != null,
           arrived,
         ],
       );

  final LogInScreenVm screen;
  final VoidCallback onLogIn;
  final VoidCallback onGatewayLeave;
  final ValueChanged<String> onRecent;
  final VoidCallback? onUseStandby;
  final VoidCallback? onFind;
  final VoidCallback onLookAgain;
  final ValueChanged<String> onPick;
  final VoidCallback onProbe;
  final VoidCallback? onOpenSettings;
  final VoidCallback? onTrust;
  final VoidCallback onCancelTrust;
  final VoidCallback onOfferUse;
  final VoidCallback onOfferNotNow;
  final VoidCallback onOfferDontAsk;
  final VoidCallback? onUnlock;
  final VoidCallback? onAutoUnlock;
  final VoidCallback onUsePassword;
  final VoidCallback onAnotherAccount;
  final VoidCallback onTick;
  final ValueChanged<String> onSso;
  final ValueChanged<String?> onKind;
  final VoidCallback? onSsoAgain;
  final VoidCallback onSsoCancel;
  final ValueChanged<String> onAskAccess;
  final VoidCallback onSignOut;
  final ValueChanged<AccessTokenDraft> onKeepAccess;
  final VoidCallback onForgetAccess;
  final bool arrived;
  final VoidCallback onArrived;
}
