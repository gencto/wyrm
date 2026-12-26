import 'package:equatable/equatable.dart';
import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';

import '../alerts/access_token_card.dart';
import '../alerts/trust_card.dart';
import '../alerts/unlock_notice.dart';
import '../alerts/unreachable_alert.dart';
import '../buttons/find_network_button.dart';
import '../buttons/log_in_button.dart';
import '../buttons/recent_chip.dart';
import '../buttons/sso_button.dart';
import '../containers/discover_panel.dart';
import '../containers/login_hero.dart';
import '../containers/no_role_panel.dart';
import '../containers/rise.dart';
import '../containers/shake.dart';
import '../containers/sso_waiting_card.dart';
import '../containers/unlock_offer.dart';
import '../containers/unlock_panel.dart';
import '../containers/welcome_panel.dart';
import '../forms/base_form.dart';
import '../indicators/arc_spinner.dart';
import '../indicators/login_steps.dart';
import '../indicators/status_dot.dart';
import '../inputs/boxed_form_field.dart';
import '../inputs/check_row.dart';
import '../inputs/kind_switch_form_field.dart';
import '../models/gateway_note.dart';
import '../models/tone.dart';
import '../models/value_changed.dart';
import '../shell/window_bar.dart';
import '../theme/extensions/colors.dart';
import '../theme/motion.dart';
import '../theme/radii.dart';
import '../theme/sizes.dart';
import '../theme/spacing.dart';
import '../theme/typography.dart';

/// Log in to a WYRM user gateway: its URL, the user and the password
/// (docs/design/specs/login.md, boards `Login`, `LoginSigning`, `LoginWrong`,
/// `LoginUnreachable`, `LoginWelcome`).
///
/// The living hero on the left, the form on the right (stacked below 1080 px
/// wide). A gateway has users made by an administrator, so there is no
/// registration and no password reset here (docs/studio.md, phase 1).
class LogInPage extends StatefulWidget {
  const LogInPage({
    required this.gateway,
    required this.user,
    required this.password,
    required this.isWaiting,
    required this.onPressedLogIn,
    required this.version,
    this.standby,
    this.gatewayTone = Tone.neutral,
    this.gatewayNote,
    this.checking = false,
    this.onGatewayLeave,
    this.recent = const [],
    this.onRecent,
    this.remember,
    this.steps = const [],
    this.step = 0,
    this.wrong = false,
    this.unreachable,
    this.onRetry,
    this.onUseStandby,
    this.tls,
    this.standbyLabel,
    this.welcome,
    this.window = const WindowBarVm(),
    this.gatewayHint,
    this.onFind,
    this.discover,
    this.onLookAgain,
    this.onPick,
    this.onProbe,
    this.onOpenSettings,
    this.trust,
    this.onTrust,
    this.onCancelTrust,
    this.offer,
    this.onOfferUse,
    this.onOfferNotNow,
    this.onOfferDontAsk,
    this.unlock,
    this.reEnable,
    this.onUnlock,
    this.onAutoUnlock,
    this.onUsePassword,
    this.onAnotherAccount,
    this.tlsTone = Tone.good,
    this.signIn,
    this.onSso,
    this.onLocalAccount,
    this.ssoWait,
    this.onSsoAgain,
    this.onSsoCancel,
    this.noRole,
    this.onAskAccess,
    this.onSignOut,
    this.access,
    this.onKeepAccess,
    this.onForgetAccess,
    super.key,
  });

  /// The company sign-in of the gateway in the field (company-signin.md
  /// §1, boards `SignIn`, `SignInSsoOnly`, `SignInLdapDown`,
  /// `SignInIdpDown`); null: the form of `login.md`.
  final SignInFormVm? signIn;

  /// A company sign-in button was pressed: its [SsoButtonVm.id].
  final ValueChanged<String>? onSso;

  /// The link `Local administrator account` under the buttons.
  final VoidCallback? onLocalAccount;

  /// The sign-in goes on in the browser (board `SignInWaiting`): the card
  /// in place of the fields.
  final SsoWaitingCardVm? ssoWait;

  /// Null while there is no address to open again.
  final VoidCallback? onSsoAgain;
  final VoidCallback? onSsoCancel;

  /// The account has no role yet (boards `SignInNoRole`, `SignInAsked`):
  /// the panel in place of the fields.
  final NoRolePanelVm? noRole;

  /// `Ask for access`: the message as typed.
  final ValueChanged<String>? onAskAccess;
  final VoidCallback? onSignOut;

  /// Cloudflare Access answered in the gateway's place (ADR 0080): the card
  /// of its service token, in place of the recent chips.
  final AccessTokenCardVm? access;
  final ValueChanged<AccessTokenDraft>? onKeepAccess;
  final VoidCallback? onForgetAccess;

  /// The main gateway URL (the first of the comma list).
  final FieldVm<String?> gateway;
  final FieldVm<String?> user;
  final FieldVm<String?> password;

  /// A log-in is in flight: the button is busy and the steps show.
  final bool isWaiting;
  final VoidCallback onPressedLogIn;

  /// `Studio <version> · <language>` at the footer's right, resolved. The
  /// board has no language or theme switchers on this page (owner decision
  /// 2026-11-08, docs/design/specs/login.md §3.8).
  final String version;

  /// The standby gateway URL (the second of the comma list); null hides
  /// `Add a standby gateway`.
  final FieldVm<String?>? standby;

  /// The gateway's last probe: good (answered), bad (no answer), neutral.
  final Tone gatewayTone;

  /// The status line: `<label> · answered in <n> ms`, `No answer from
  /// <label>`, a picked row or the hint; its text is said here.
  final GatewayNote? gatewayNote;

  /// The gateway is being probed: the spinner in the field.
  final bool checking;

  /// The gateway field lost the focus: probe it.
  final VoidCallback? onGatewayLeave;

  /// The recent gateways, newest first.
  final List<RecentChipVm> recent;

  /// A recent chip was tapped: its [RecentChipVm.id].
  final ValueChanged<String>? onRecent;

  /// `Remember the gateway and user on this computer`.
  final FieldVm<bool>? remember;

  /// The three steps of a log-in, resolved; shown while [isWaiting].
  final List<String> steps;

  /// The running step, 0-based.
  final int step;

  /// The gateway refused the user or the password: the password's border,
  /// the shake, the message and the focus back in the password.
  final bool wrong;

  /// The gateway did not answer: the alert above the form.
  final UnreachableAlertVm? unreachable;
  final VoidCallback? onRetry;
  final VoidCallback? onUseStandby;

  /// `TLS · certificate of the <site> CA` for an `https` gateway, resolved.
  final String? tls;

  /// `Standby: <host:port>` once one is set; null shows
  /// `Add a standby gateway`.
  final String? standbyLabel;

  /// Logged in, the tree is opening: the welcome in place of the form.
  final WelcomePanelVm? welcome;

  /// The frameless window's side of the page: its top 40 px (the hero's
  /// top padding) are the window's drag area (docs/studio.md §7.1).
  final WindowBarVm window;

  /// The gateway field's placeholder.
  final String? gatewayHint;

  /// `Find on this network` beside the gateway field toggles the panel
  /// (docs/design/specs/unlock-discover.md §4); null hides the button.
  final VoidCallback? onFind;

  /// The panel of found gateways, in place of the recent chips; null while
  /// it is closed.
  final DiscoverPanelVm? discover;
  final VoidCallback? onLookAgain;

  /// A found row was picked: its site.
  final ValueChanged<String>? onPick;
  final VoidCallback? onProbe;
  final VoidCallback? onOpenSettings;

  /// The certificate check of a found gateway, in place of the panel; the
  /// form below is dimmed until it is answered.
  final TrustCardVm? trust;
  final VoidCallback? onTrust;
  final VoidCallback? onCancelTrust;

  /// The lock of the footer's TLS line: good, or warn while the CA is not
  /// trusted yet.
  final Tone tlsTone;

  /// After a password login: `Unlock with <name> next time?` (board
  /// `UnlockOffer`) in place of the form, before the welcome.
  final UnlockOfferVm? offer;
  final VoidCallback? onOfferUse;
  final VoidCallback? onOfferNotNow;
  final VoidCallback? onOfferDontAsk;

  /// A device key is in play (boards `Unlock`, `UnlockFallback`,
  /// `UnlockChanged`, `UnlockSignedOut`, `UnlockLinux`): the account form
  /// in place of the fields. Its password is [password].
  final UnlockPanelVm? unlock;
  final FieldVm<bool>? reEnable;

  /// The round button and Enter; null while the key cannot be tried.
  final VoidCallback? onUnlock;

  /// The page's own prompt, once, when the window has or gets the focus
  /// (unlock-discover.md §2); the business side makes it once.
  final VoidCallback? onAutoUnlock;
  final VoidCallback? onUsePassword;
  final VoidCallback? onAnotherAccount;

  @override
  State<LogInPage> createState() => _LogInPageState();
}

class _LogInPageState extends State<LogInPage> {
  final _passwordFocus = FocusNode();
  var _standbyOpen = false;
  AppLifecycleListener? _lifecycle;

  @override
  void initState() {
    super.initState();
    // The window gets the focus: the one prompt the page opens by itself.
    _lifecycle = AppLifecycleListener(onResume: _auto);
    WidgetsBinding.instance.addPostFrameCallback((_) {
      final state = WidgetsBinding.instance.lifecycleState;
      if (state == null || state == AppLifecycleState.resumed) {
        _auto();
      }
    });
  }

  void _auto() {
    final u = widget.unlock;
    if (mounted && u != null && !u.password && widget.onUnlock != null) {
      widget.onAutoUnlock?.call();
    }
  }

  @override
  void didUpdateWidget(LogInPage old) {
    super.didUpdateWidget(old);
    // The unlock form came after the page opened (the device record is
    // read after the first frame).
    if (widget.unlock != null && old.unlock == null) {
      WidgetsBinding.instance.addPostFrameCallback((_) {
        final state = WidgetsBinding.instance.lifecycleState;
        if (state == null || state == AppLifecycleState.resumed) {
          _auto();
        }
      });
    }
    // Focus back in the password once the refused log-in is over: while it
    // runs the field is disabled and cannot take the focus.
    final settled = widget.wrong && !widget.isWaiting;
    if (settled && !(old.wrong && !old.isWaiting)) {
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (mounted) {
          _passwordFocus.requestFocus();
        }
      });
    }
  }

  @override
  void dispose() {
    _lifecycle?.dispose();
    _passwordFocus.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    return Scaffold(
      backgroundColor: c.ground0,
      // The board's type: Plex Sans 14 in `text1` at the font's own line
      // height (CSS `normal`), not the theme's body style.
      body: DefaultTextStyle(
        style: TextStyle(
          fontFamily: AppFonts.sans,
          fontSize: FontSizes.lg,
          color: c.text1,
        ),
        child: Stack(
          children: [
            Positioned.fill(child: _body(context)),
            Positioned(
              top: 0,
              left: 0,
              right: 0,
              height: AppSizes.windowDrag,
              child: WindowBar(
                vm: widget.window,
                child: const SizedBox.expand(),
              ),
            ),
          ],
        ),
      ),
    );
  }

  /// The hero beside the form, or above it below 1080 px.
  Widget _body(BuildContext context) => LayoutBuilder(
    builder: (context, box) {
      if (box.maxWidth >= 1080) {
        return Row(
          crossAxisAlignment: .stretch,
          children: [
            Expanded(
              child: LoginHero(underButtons: widget.window.leading > 0),
            ),
            // The boards *Discover…* give the form 40 more while the panel
            // or the trust card is open (560, content 460).
            SizedBox(
              width: _finding
                  ? AppSizes.logInPanelFinding
                  : AppSizes.logInPanel,
              child: _panel(context),
            ),
          ],
        );
      }
      final small = box.maxWidth < 700;
      return SingleChildScrollView(
        child: Column(
          crossAxisAlignment: .stretch,
          children: [
            SizedBox(
              // Under the window buttons the logo starts lower: the hero
              // grows by as much, so its text keeps its room.
              height: small
                  ? AppSizes.heroSmall
                  : widget.window.leading > 0
                  ? AppSizes.heroStacked + LoginHero.buttonsClearance
                  : AppSizes.heroStacked,
              child: LoginHero(
                size: small ? LoginHeroSize.small : LoginHeroSize.stacked,
                underButtons: widget.window.leading > 0,
              ),
            ),
            _form(context),
          ],
        ),
      );
    },
  );

  /// The form panel: padding 40 × 32, the content centred, at most 420 wide.
  Widget _panel(BuildContext context) => LayoutBuilder(
    builder: (context, box) => SingleChildScrollView(
      child: ConstrainedBox(
        constraints: BoxConstraints(minHeight: box.maxHeight),
        child: Center(child: _form(context)),
      ),
    ),
  );

  Widget _form(BuildContext context) => Padding(
    padding: Insets.logInForm,
    child: Center(
      child: ConstrainedBox(
        constraints: BoxConstraints(
          maxWidth: _finding ? AppSizes.logInFormFinding : AppSizes.logInForm,
        ),
        child: AnimatedSwitcher(
          duration: reduceMotion(context) ? .zero : Motion.fadeOut,
          child: switch ((widget.welcome, widget.offer, widget.unlock)) {
            (final vm?, _, _) => Rise(
              key: const ValueKey('welcome'),
              child: WelcomePanel(vm: vm),
            ),
            (null, final offer?, _) => KeyedSubtree(
              key: const ValueKey('offer'),
              child: UnlockOffer(
                vm: offer,
                onUse: widget.onOfferUse ?? () {},
                onNotNow: widget.onOfferNotNow ?? () {},
                onDontAsk: widget.onOfferDontAsk ?? () {},
              ),
            ),
            (null, null, _) when widget.noRole != null => KeyedSubtree(
              key: const ValueKey('noRole'),
              child: _aside(
                context,
                NoRolePanel(
                  vm: widget.noRole!,
                  onAsk: widget.onAskAccess ?? (_) {},
                  onSignOut: widget.onSignOut ?? () {},
                ),
              ),
            ),
            (null, null, _) when widget.ssoWait != null => KeyedSubtree(
              key: const ValueKey('ssoWait'),
              child: _aside(
                context,
                SsoWaitingCard(
                  vm: widget.ssoWait!,
                  onAgain: widget.onSsoAgain,
                  onCancel: widget.onSsoCancel ?? () {},
                ),
              ),
            ),
            (null, null, final unlock?) => KeyedSubtree(
              key: const ValueKey('unlock'),
              child: UnlockPanel(
                vm: unlock,
                passwordField: widget.password,
                reEnableField: widget.reEnable,
                onUnlock: widget.onUnlock,
                onLogIn: widget.onPressedLogIn,
                onAnother: widget.onAnotherAccount ?? () {},
                onUsePassword: widget.onUsePassword,
                onSso: widget.onSso,
                busy: widget.isWaiting,
                wrong: widget.wrong,
                unreachable: widget.unreachable,
                onRetry: widget.onRetry,
                onUseStandby: widget.onUseStandby,
              ),
            ),
            _ => KeyedSubtree(
              key: const ValueKey('form'),
              child: _fields(context),
            ),
          },
        ),
      ),
    ),
  );

  Widget _fields(BuildContext context) {
    final busy = widget.isWaiting;
    return BaseForm(
      builder: (context, form) {
        void submit() {
          if (!busy && form.validateAndSave()) {
            widget.onPressedLogIn();
          }
        }

        return Column(
          crossAxisAlignment: .stretch,
          spacing: 22,
          children: [
            _title(context),
            if (widget.unreachable case final alert? when !_blocked)
              Rise(
                child: UnreachableAlert(
                  vm: alert,
                  onRetry: widget.onRetry ?? submit,
                  onStandby: widget.onUseStandby,
                ),
              ),
            Column(
              crossAxisAlignment: .stretch,
              spacing: 16,
              children: [
                Rise(order: 1, child: _gateway(context)),
                if (_finding)
                  Rise(
                    order: 2,
                    child: Opacity(
                      opacity: widget.trust == null ? 1 : .4,
                      child: Column(
                        crossAxisAlignment: .stretch,
                        spacing: 16,
                        children: [
                          // While the panel is open the form is the
                          // board's compact one: user and password side by
                          // side, Remember out of the way.
                          Row(
                            crossAxisAlignment: .start,
                            spacing: 12,
                            children: [
                              Expanded(child: _user()),
                              Expanded(child: _password(submit)),
                            ],
                          ),
                          LogInButton(onPressed: submit, busy: busy),
                          if (busy && widget.steps.isNotEmpty)
                            LoginSteps(
                              steps: widget.steps,
                              current: widget.step,
                            ),
                        ],
                      ),
                    ),
                  )
                else if (_blocked)
                  const SizedBox.shrink()
                else if (widget.signIn case final signIn?)
                  ..._signIn(context, signIn, submit)
                else ...[
                  Rise(order: 2, child: _user()),
                  Rise(order: 3, child: _password(submit)),
                  if (widget.remember case final remember?)
                    Rise(
                      order: 4,
                      child: CheckRow(
                        vm: remember,
                        label: S.current.rememberGatewayAndUser,
                      ),
                    ),
                  Rise(
                    order: 4,
                    child: LogInButton(onPressed: submit, busy: busy),
                  ),
                  if (busy && widget.steps.isNotEmpty)
                    LoginSteps(steps: widget.steps, current: widget.step),
                ],
              ],
            ),
            Rise(order: 4, child: _footer(context)),
          ],
        );
      },
    );
  }

  /// `Log in` and its lead.
  Widget _title(BuildContext context) {
    final c = context.colors;
    return Rise(
      child: Column(
        crossAxisAlignment: .start,
        spacing: AppSpacing.cardLines,
        children: [
          Text(
            S.current.logIn,
            style: TextStyle(
              fontSize: FontSizes.pageTitle,
              fontWeight: .w600,
              letterSpacing: Trackings.pageTitle,
              color: c.text1,
            ),
          ),
          Text(
            S.current.logInLead,
            style: TextStyle(fontSize: FontSizes.lg, color: c.text3),
          ),
        ],
      ),
    );
  }

  /// The title, [child] in place of the fields, and the footer: a browser
  /// sign-in that is waiting, an account without a role.
  Widget _aside(BuildContext context, Widget child) => Column(
    crossAxisAlignment: .stretch,
    spacing: AppSpacing.logInBlocks,
    children: [
      _title(context),
      Rise(order: 1, child: child),
      Rise(order: 2, child: _footer(context)),
    ],
  );

  /// The company sign-in under the gateway (company-signin.md §1): its
  /// buttons, then, where a password is a way in, the divider, the kinds
  /// of account, the notice of a directory that did not answer, user and
  /// password side by side, the hint, a refusal and `Log in`.
  List<Widget> _signIn(
    BuildContext context,
    SignInFormVm vm,
    VoidCallback submit,
  ) {
    final c = context.colors;
    final busy = widget.isWaiting;
    final small = TextStyle(
      fontSize: FontSizes.sm,
      height: LineHeights.body,
      color: c.text4,
    );
    return [
      if (vm.sso.isNotEmpty)
        Rise(
          order: 2,
          child: Column(
            crossAxisAlignment: .stretch,
            spacing: AppSpacing.signInWays,
            children: [
              for (final b in vm.sso)
                SsoButton(
                  key: ValueKey(b.id),
                  vm: b,
                  onPressed: busy || widget.onSso == null
                      ? null
                      : () => widget.onSso!(b.id),
                ),
            ],
          ),
        ),
      if (vm.divider case final or?)
        Rise(
          order: 2,
          child: Row(
            spacing: AppSpacing.signInMark,
            children: [
              Expanded(child: Divider(color: c.line1)),
              Text(or, style: small),
              Expanded(child: Divider(color: c.line1)),
            ],
          ),
        ),
      if (vm.kinds case final kinds?)
        Rise(order: 3, child: KindSwitchFormField(vm: kinds)),
      if (vm.notice case final notice?) UnlockNotice(vm: notice),
      if (vm.form)
        Rise(
          order: 3,
          child: Column(
            crossAxisAlignment: .stretch,
            spacing: AppSpacing.logInFields,
            children: [
              Row(
                crossAxisAlignment: .start,
                spacing: AppSpacing.signInMark,
                children: [
                  Expanded(child: _user(vm.userLabel)),
                  Expanded(child: _password(submit)),
                ],
              ),
              if (vm.hint case final hint?) Text(hint, style: small),
              if (vm.refusal case final refusal?)
                Semantics(
                  liveRegion: true,
                  child: Text(
                    refusal,
                    style: TextStyle(
                      fontSize: FontSizes.md,
                      height: LineHeights.body,
                      color: c.badText,
                    ),
                  ),
                ),
              if (widget.remember case final remember?)
                CheckRow(
                  vm: remember,
                  label: S.current.rememberGatewayAndUser,
                ),
              LogInButton(onPressed: submit, busy: busy, outlined: vm.outlined),
              if (busy && widget.steps.isNotEmpty)
                LoginSteps(steps: widget.steps, current: widget.step),
            ],
          ),
        ),
      if (vm.localLink case final link?)
        Rise(
          order: 3,
          child: Center(
            child: InkWell(
              onTap: busy ? null : widget.onLocalAccount,
              child: Padding(
                padding: Insets.textLink,
                child: Text(
                  link,
                  style: TextStyle(
                    fontSize: FontSizes.md,
                    color: c.text2,
                    decoration: .underline,
                    decorationColor: c.text2,
                  ),
                ),
              ),
            ),
          ),
        ),
      if (vm.newer case final newer?)
        Rise(
          order: 3,
          child: Text(newer, textAlign: .center, style: small),
        ),
    ];
  }

  /// Cloudflare Access hides the gateway: its ways to sign in are not known
  /// yet, so the page offers none of them.
  bool get _blocked => widget.access?.blocks ?? false;

  /// The panel or the trust card is open.
  bool get _finding => widget.discover != null || widget.trust != null;

  Widget _user([String? label]) => BoxedFormField(
    vm: widget.user,
    label: label ?? S.current.user,
    autofillHints: const [AutofillHints.username],
    textInputAction: .next,
  );

  Widget _password(VoidCallback submit) => Shake(
    trigger: widget.wrong ? true : null,
    child: BoxedFormField(
      vm: widget.password,
      label: S.current.password,
      obscure: true,
      alert: widget.wrong,
      focusNode: _passwordFocus,
      keyboardType: .visiblePassword,
      autofillHints: const [AutofillHints.password],
      textInputAction: .done,
      onSubmitted: (_) => submit(),
    ),
  );

  Widget _gateway(BuildContext context) {
    final c = context.colors;
    final dot = switch (widget.gatewayTone) {
      .good => c.good,
      .bad => c.bad,
      .warn => c.warn,
      _ => c.muted,
    };
    final bad = widget.gatewayTone == .bad;
    final warn = widget.gatewayTone == .warn;
    return Column(
      crossAxisAlignment: .stretch,
      spacing: 8,
      children: [
        BoxedFormField(
          vm: widget.gateway,
          label: S.current.gateway,
          mono: true,
          alert: widget.unreachable != null,
          keyboardType: .url,
          autofillHints: const [AutofillHints.url],
          textInputAction: .next,
          onLeave: widget.onGatewayLeave,
          hint: widget.gatewayHint,
          border: warn ? c.noticeLine : null,
          leading: StatusDot(
            color: dot,
            halo: widget.gatewayTone == .neutral ? 0 : 4,
          ),
          beside: widget.onFind == null
              ? null
              : FindNetworkButton(
                  onPressed: widget.onFind,
                  open: widget.discover != null,
                ),
          trailing: widget.checking
              ? ArcSpinner(
                  color: c.text4,
                  label: S.current.checkingGateway,
                )
              : null,
        ),
        if (widget.gatewayNote case final note?)
          Text(
            [note.text, ?widget.signIn?.note].join(' · '),
            style: TextStyle(
              fontSize: FontSizes.sm,
              color: bad ? c.badText : c.text4,
            ),
          ),
        if (widget.trust case final t?)
          Padding(
            padding: Insets.underGateway,
            child: TrustCard(
              vm: t,
              onTrust: widget.onTrust ?? () {},
              onCancel: widget.onCancelTrust ?? () {},
            ),
          )
        else if (widget.discover case final d?)
          Padding(
            padding: Insets.underGateway,
            child: DiscoverPanel(
              vm: d,
              onLookAgain: widget.onLookAgain ?? () {},
              onPick: widget.onPick ?? (_) {},
              onProbe: widget.onProbe ?? () {},
              onOpenSettings: widget.onOpenSettings,
            ),
          )
        else if (widget.access case final a?)
          Padding(
            padding: Insets.underGateway,
            child: AccessTokenCard(
              // another gateway's card starts with empty fields
              key: ValueKey(a.host),
              vm: a,
              onKeep: widget.onKeepAccess ?? (_) {},
              onForget: widget.onForgetAccess ?? () {},
            ),
          )
        else if (widget.recent.isNotEmpty)
          Wrap(
            spacing: 6,
            runSpacing: 6,
            children: [
              for (final r in widget.recent)
                RecentChip(
                  vm: r,
                  onTap: widget.onRecent == null
                      ? null
                      : () => widget.onRecent!(r.id),
                ),
            ],
          ),
        if (_standbyOpen && widget.standby != null)
          BoxedFormField(
            vm: widget.standby!,
            label: S.current.standbyGateway,
            mono: true,
            keyboardType: .url,
            onLeave: widget.onGatewayLeave,
            leading: StatusDot(color: c.muted, halo: 4),
          ),
      ],
    );
  }

  Widget _footer(BuildContext context) {
    final c = context.colors;
    final note = TextStyle(fontSize: FontSizes.sm, color: c.text4);
    return Container(
      padding: Insets.footer,
      decoration: BoxDecoration(
        border: Border(top: BorderSide(color: c.ground3)),
      ),
      child: Column(
        crossAxisAlignment: .stretch,
        spacing: 8,
        children: [
          Wrap(
            spacing: 16,
            runSpacing: 8,
            crossAxisAlignment: .center,
            children: [
              if (widget.tls case final tls?)
                Row(
                  mainAxisSize: .min,
                  spacing: 6,
                  children: [
                    CustomPaint(
                      size: const Size.square(13),
                      painter: _Lock(
                        widget.tlsTone == .warn ? c.warn : c.good,
                      ),
                    ),
                    Text(tls, style: note),
                  ],
                ),
              if (widget.standby != null)
                InkWell(
                  onTap: () => setState(() => _standbyOpen = !_standbyOpen),
                  child: Text(
                    widget.standbyLabel ?? S.current.addStandby,
                    style: note.copyWith(
                      color: c.text2,
                      decoration: .underline,
                      decorationColor: c.text2,
                    ),
                  ),
                ),
            ],
          ),
          Align(
            alignment: .centerRight,
            child: Text(widget.version, style: note),
          ),
        ],
      ),
    );
  }
}

/// The company sign-in of the log-in form, worded (company-signin.md §1).
final class SignInFormVm extends Equatable {
  const SignInFormVm({
    required this.sso,
    required this.form,
    this.note,
    this.divider,
    this.kinds,
    this.notice,
    this.userLabel,
    this.hint,
    this.refusal,
    this.outlined = false,
    this.localLink,
    this.newer,
  });

  /// One button per sign-in in the browser.
  final IList<SsoButtonVm> sso;

  /// A password is a way in here: the fields and `Log in` show.
  final bool form;

  /// After the gateway's status line: `sign-in: Entra ID, CORP directory`.
  final String? note;

  /// `or with a password`, between the buttons and the form.
  final String? divider;

  /// The kinds of account: a directory's id, or null for the gateway's
  /// own local accounts.
  final ChoiceVm<String?>? kinds;

  /// A directory did not answer (board `SignInLdapDown`).
  final UnlockNoticeVm? notice;

  /// The user field's label (`CORP user`); the plain one when null.
  final String? userLabel;

  /// What to type, under the fields.
  final String? hint;

  /// Why the gateway did not take the log-in, in coral under the fields.
  final String? refusal;

  /// A company sign-in button is the main way: `Log in` is outlined.
  final bool outlined;

  /// `Local administrator account`: opens the form (board
  /// `SignInSsoOnly`).
  final String? localLink;

  /// `<labels> needs a newer WYRM Studio.`: the methods of a kind this
  /// Studio does not know, under every way it has.
  final String? newer;

  @override
  List<Object?> get props => [
    sso,
    form,
    note,
    divider,
    kinds,
    notice,
    userLabel,
    hint,
    refusal,
    outlined,
    localLink,
    newer,
  ];
}

/// The board's lock: `M6 11h12v9H6z M8 11V7a4 4 0 0 1 8 0v4`, stroke 2.
class _Lock extends CustomPainter {
  _Lock(this.color);

  final Color color;

  @override
  void paint(Canvas canvas, Size size) {
    final k = size.width / 24;
    canvas
      ..save()
      ..scale(k)
      ..drawPath(
        Path()
          ..addRect(const Rect.fromLTWH(6, 11, 12, 9))
          ..moveTo(8, 11)
          ..lineTo(8, 7)
          ..arcToPoint(
            const Offset(16, 7),
            radius: const Radius.circular(AppRadii.chip),
          )
          ..lineTo(16, 11),
        Paint()
          ..color = color
          ..style = .stroke
          ..strokeWidth = 2
          ..strokeCap = .round,
      )
      ..restore();
  }

  @override
  bool shouldRepaint(_Lock old) => old.color != color;
}
