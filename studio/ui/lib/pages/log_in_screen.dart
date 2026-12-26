import 'package:equatable/equatable.dart';
import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';

import '../alerts/access_token_card.dart';
import '../alerts/trust_card.dart';
import '../alerts/unlock_notice.dart';
import '../alerts/unreachable_alert.dart';
import '../buttons/found_gateway_row.dart';
import '../buttons/recent_chip.dart';
import '../buttons/sso_button.dart';
import '../containers/discover_panel.dart';
import '../containers/no_role_panel.dart';
import '../containers/sso_waiting_card.dart';
import '../containers/unlock_offer.dart';
import '../containers/unlock_panel.dart';
import '../containers/welcome_panel.dart';
import '../indicators/biometric_icon.dart';
import '../models/gateway_note.dart';
import '../models/group_names.dart';
import '../models/tone.dart';
import '../models/value_changed.dart';
import '../shell/window_bar.dart';
import 'log_in_data.dart';
import 'log_in_page.dart';

/// What the log-in page shows, as typed values (login.md,
/// unlock-discover.md); [LogInScreen] words it.
final class LogInScreenVm extends Equatable {
  const LogInScreenVm({
    required this.gateway,
    required this.user,
    required this.password,
    required this.remember,
    required this.reEnable,
    required this.version,
    required this.fieldLabel,
    this.window = const WindowBarVm(),
    this.standby,
    this.busy = false,
    this.reach = Tone.neutral,
    this.note,
    this.checking = false,
    this.recent = const [],
    this.step = 0,
    this.wrong = false,
    this.unreachable,
    this.tls,
    this.standbyHost,
    this.welcome,
    this.offer,
    this.unlock,
    this.discover,
    this.trust,
    this.signIn,
    this.ssoWait,
    this.noRole,
    this.access,
  });

  final WindowBarVm window;

  /// The main gateway and the standby (null hides `Add a standby
  /// gateway`).
  final FieldVm<String?> gateway;
  final FieldVm<String?>? standby;
  final FieldVm<String?> user;

  /// The password; the page says when the gateway refused it ([wrong]).
  final FieldVm<String?> password;
  final FieldVm<bool> remember;
  final FieldVm<bool> reEnable;

  /// Studio's version, in the footer.
  final String version;

  /// A log-in is in flight.
  final bool busy;

  /// The field's dot.
  final Tone reach;

  /// The status line under the field.
  final GatewayNote? note;
  final bool checking;
  final List<RecentGatewayData> recent;

  /// The field's gateway as the first sign-in step names it.
  final String fieldLabel;

  /// The running step of a log-in, 0-based.
  final int step;
  final bool wrong;
  final UnreachableData? unreachable;
  final TlsNote? tls;

  /// The standby's `host:port` once one is set.
  final String? standbyHost;
  final WelcomeData? welcome;
  final OfferData? offer;
  final UnlockData? unlock;
  final DiscoverData? discover;
  final TrustData? trust;

  /// The company sign-in the gateway offers (company-signin.md §1); null:
  /// the form of `login.md`.
  final SignInData? signIn;

  /// A sign-in that goes on in the browser.
  final SsoWaitData? ssoWait;

  /// The account signed in and has no role yet.
  final NoRoleData? noRole;

  /// Cloudflare Access hides the field's gateway: its token is asked for.
  final AccessTokenCardVm? access;

  @override
  List<Object?> get props => [
    window,
    gateway,
    standby,
    user,
    password,
    remember,
    reEnable,
    version,
    busy,
    reach,
    note,
    checking,
    recent,
    fieldLabel,
    step,
    wrong,
    unreachable,
    tls,
    standbyHost,
    welcome,
    offer,
    unlock,
    discover,
    trust,
    signIn,
    ssoWait,
    noRole,
    access,
  ];
}

/// The log-in page from typed values: it words them in the language on
/// screen and draws them with [LogInPage]. Every control reports to its
/// callback; the page decides nothing.
class LogInScreen extends StatelessWidget {
  const LogInScreen({
    required this.vm,
    required this.onLogIn,
    required this.onGatewayLeave,
    required this.onRecent,
    required this.onLookAgain,
    required this.onPick,
    required this.onProbe,
    required this.onCancelTrust,
    required this.onOfferUse,
    required this.onOfferNotNow,
    required this.onOfferDontAsk,
    required this.onUsePassword,
    required this.onAnotherAccount,
    required this.onSso,
    required this.onKind,
    required this.onSsoCancel,
    required this.onAskAccess,
    required this.onSignOut,
    required this.onKeepAccess,
    required this.onForgetAccess,
    this.onSsoAgain,
    this.onUseStandby,
    this.onFind,
    this.onOpenSettings,
    this.onTrust,
    this.onUnlock,
    this.onAutoUnlock,
    super.key,
  });

  /// The placeholder of the gateway field.
  static const gatewayHint = 'https://host:port';

  /// The command that shows a broker's CA code on its host.
  static const fingerprintCommand = 'wyrmd ca fingerprint';

  final LogInScreenVm vm;
  final VoidCallback onLogIn;
  final VoidCallback onGatewayLeave;

  /// A recent chip: its gateway text.
  final ValueChanged<String> onRecent;
  final VoidCallback? onUseStandby;
  final VoidCallback? onFind;
  final VoidCallback onLookAgain;

  /// A found row: its site.
  final ValueChanged<String> onPick;
  final VoidCallback onProbe;
  final VoidCallback? onOpenSettings;
  final VoidCallback? onTrust;
  final VoidCallback onCancelTrust;
  final VoidCallback onOfferUse;
  final VoidCallback onOfferNotNow;
  final VoidCallback onOfferDontAsk;

  /// The round button; null while the key cannot be tried.
  final VoidCallback? onUnlock;
  final VoidCallback? onAutoUnlock;
  final VoidCallback onUsePassword;
  final VoidCallback onAnotherAccount;

  /// A company sign-in button: its method's id.
  final ValueChanged<String> onSso;

  /// A kind of account was picked: a directory's id, or null for the
  /// gateway's own local accounts.
  final ValueChanged<String?> onKind;

  /// `Open the browser again`; null while there is no address yet.
  final VoidCallback? onSsoAgain;
  final VoidCallback onSsoCancel;

  /// `Ask for access`: the message as typed.
  final ValueChanged<String> onAskAccess;
  final VoidCallback onSignOut;

  /// `Keep and try again` and `Forget the token` of [LogInScreenVm.access].
  final ValueChanged<AccessTokenDraft> onKeepAccess;
  final VoidCallback onForgetAccess;

  @override
  Widget build(BuildContext context) {
    final s = S.current;
    final p = vm.password;
    final signIn = switch (vm.signIn) {
      final d? => _signIn(d),
      null => null,
    };
    return LogInPage(
      window: vm.window,
      gateway: vm.gateway,
      // The user and the password must be there: the screen asks for them
      // itself.
      user: FieldVm(
        value: vm.user.value,
        onChanged: vm.user.onChanged,
        validator: requiredFieldError,
        error: vm.user.error,
        enabled: vm.user.enabled,
      ),
      password: FieldVm(
        value: p.value,
        onChanged: p.onChanged,
        validator: requiredFieldError,
        // Beside the user field there is no room under the password: the
        // sign-in form says it under both.
        error: vm.wrong && signIn == null ? s.wrongPassword : null,
        enabled: p.enabled,
      ),
      signIn: signIn,
      onSso: onSso,
      onLocalAccount: () => onKind(null),
      ssoWait: switch (vm.ssoWait) {
        final w? => _ssoWait(w),
        null => null,
      },
      onSsoAgain: onSsoAgain,
      onSsoCancel: onSsoCancel,
      noRole: switch (vm.noRole) {
        final n? => _noRole(n),
        null => null,
      },
      onAskAccess: onAskAccess,
      onSignOut: onSignOut,
      access: vm.access,
      onKeepAccess: onKeepAccess,
      onForgetAccess: onForgetAccess,
      isWaiting: vm.busy,
      onPressedLogIn: onLogIn,
      // The board shows the language in use, not a switcher (owner decision
      // 2026-11-08, docs/design/specs/login.md §3.8).
      version: _version(vm.version),
      standby: vm.standby,
      gatewayTone: vm.reach,
      gatewayNote: vm.note,
      checking: vm.checking,
      onGatewayLeave: onGatewayLeave,
      recent: [
        for (final r in vm.recent)
          RecentChipVm(
            id: r.text,
            label: r.label,
            tone: r.reach.tone,
            current: r.current,
          ),
      ],
      onRecent: onRecent,
      remember: vm.remember,
      steps: [
        s.stepReaching(vm.fieldLabel),
        s.stepChecking,
        s.stepReading,
      ],
      step: vm.step,
      wrong: vm.wrong,
      unreachable: switch (vm.unreachable) {
        final u? => UnreachableAlertVm(
          detail: [u.gateway, ?u.reason?.words].join(' · '),
          advice: s.unreachableAdvice,
          standby: u.standby,
        ),
        null => null,
      },
      onRetry: onLogIn,
      onUseStandby: onUseStandby,
      tls: vm.tls?.text,
      tlsTone: vm.tls?.tone ?? Tone.good,
      standbyLabel: switch (vm.standbyHost) {
        final h? => s.standbyIs(h),
        null => null,
      },
      welcome: switch (vm.welcome) {
        final w? => _welcome(w),
        null => null,
      },
      gatewayHint: gatewayHint,
      onFind: onFind,
      discover: switch (vm.discover) {
        final d? => _discover(d),
        null => null,
      },
      onLookAgain: onLookAgain,
      onPick: onPick,
      onProbe: onProbe,
      onOpenSettings: onOpenSettings,
      trust: switch (vm.trust) {
        final t? => _trust(t),
        null => null,
      },
      onTrust: onTrust,
      onCancelTrust: onCancelTrust,
      offer: switch (vm.offer) {
        final o? => _offer(o),
        null => null,
      },
      onOfferUse: onOfferUse,
      onOfferNotNow: onOfferNotNow,
      onOfferDontAsk: onOfferDontAsk,
      unlock: switch (vm.unlock) {
        final u? => _unlock(u),
        null => null,
      },
      reEnable: vm.reEnable,
      onUnlock: onUnlock,
      onAutoUnlock: onAutoUnlock,
      onUsePassword: onUsePassword,
      onAnotherAccount: onAnotherAccount,
    );
  }

  static String _version(String version) =>
      S.current.studioVersion(version, S.current.languageName);

  /// `a`, `a and b`, `a, b and c`.
  static String _list(List<String> items) => switch (items) {
    [] => '',
    [final one] => one,
    [...final head, final last] => S.current.listAnd(head.join(', '), last),
  };

  /// `a`, `a or b`, `a, b or c`.
  static String _either(List<String> items) => switch (items) {
    [] => '',
    [final one] => one,
    [...final head, final last] => S.current.listOr(head.join(', '), last),
  };

  /// ` Use a or b.` after a refusal, or nothing when no way is left.
  static String _use(List<String> ways) =>
      ways.isEmpty ? '' : ' ${S.current.signInUse(_either(ways))}';

  /// The company sign-in of the form (company-signin.md §1).
  SignInFormVm _signIn(SignInData d) {
    final s = S.current;
    final admins = d.local == LocalAccounts.adminsOnly;
    final local = d.local != LocalAccounts.off;
    final chosen = d.directories.where((x) => x.id == d.directory).firstOrNull;
    final form = chosen != null || (d.localOpen && local);
    final down = d.refusal is DirectoryDown;
    final usable = [
      for (final m in d.sso)
        if (m.problem != SsoProblem.idpDown) m.label,
    ];
    final localWay = admins ? s.signInWayLocalAdmin : s.signInWayLocal;
    final kinds = [
      for (final x in d.directories)
        ChoiceItemVm<String?>(
          value: x.id,
          label: s.signInDirectoryOf(x.label),
        ),
      if (local)
        ChoiceItemVm<String?>(
          value: null,
          label: admins ? s.signInKindLocalAdmin : s.signInKindLocal,
        ),
    ];
    return SignInFormVm(
      sso: [
        for (final m in d.sso)
          SsoButtonVm(
            id: m.id,
            label: s.signInContinueWith(m.label),
            icon: m.icon,
            down: m.problem == SsoProblem.idpDown,
            busy: m.busy,
            tall: !form,
            note: switch (m.problem) {
              null => null,
              SsoProblem.idpDown =>
                s.signInIdpDown(d.site, m.label) +
                    _use([
                      if (d.directories.firstOrNull case final x?)
                        s.signInWayPassword((chosen ?? x).label),
                      if (local) localWay,
                    ]),
              SsoProblem.cancelled => s.signInSsoCancelled,
              SsoProblem.refused => s.signInSsoRefused(d.site, m.label),
              SsoProblem.noAnswer => s.signInSsoNoAnswer(d.site),
            },
          ),
      ].lock,
      form: form,
      note: vm.note is GatewayAnswered
          ? s.signInNote(
              [
                for (final m in d.sso) m.label,
                for (final x in d.directories) s.signInDirectoryOf(x.label),
                if (local && admins) s.signInNoteLocalAdmins,
                if (local && !admins) s.signInNoteLocal,
              ].join(', '),
            )
          : null,
      divider: form && d.sso.isNotEmpty ? s.signInOrPassword : null,
      kinds: form && (d.sso.isNotEmpty || kinds.length > 1)
          ? ChoiceVm<String?>(
              value: chosen?.id,
              items: kinds,
              onChanged: onKind,
              enabled: !vm.busy,
            )
          : null,
      notice: switch (d.refusal) {
        DirectoryDown(:final label, :final seconds) => UnlockNoticeVm(
          title: s.signInDirectoryDownTitle(label),
          text:
              (seconds == null
                  ? s.signInDirectoryDown(d.site)
                  : s.signInDirectoryDownIn(d.site, seconds)) +
              _use([...usable, if (local) localWay]),
          tone: Tone.bad,
        ),
        _ => null,
      },
      userLabel: chosen == null
          ? s.signInLocalUser
          : s.signInUserOf(chosen.label),
      hint: chosen != null
          ? s.signInHintDirectory
          : admins
          ? s.signInHintLocalAdmins(d.site)
          : s.signInHintLocal(d.site),
      refusal: switch (d.refusal) {
        LocalNotAllowed() =>
          s.signInLocalNotAllowed(d.site) +
              _use([
                for (final m in d.sso) m.label,
                for (final x in d.directories) s.signInDirectoryOf(x.label),
              ]),
        AccountDisabled() => s.signInAccountDisabled(d.site),
        NameClash(:final name) => s.signInNameClash(name, d.site),
        DirectoryDown() => null,
        null => vm.wrong ? s.wrongPassword : null,
      },
      // The board: `Log in` is the main way once no browser sign-in can be
      // used, a directory did not answer, or the form was opened by the
      // link under the only button.
      outlined: usable.isNotEmpty && !down && d.directories.isNotEmpty,
      localLink: !form && local && d.sso.isNotEmpty
          ? (admins ? s.signInLocalLinkAdmin : s.signInLocalLink)
          : null,
      newer: d.newer.isEmpty
          ? null
          : s.signInNewer(d.newer.length, d.newer.join(', ')),
    );
  }

  /// The card of a sign-in that goes on in the browser (board
  /// `SignInWaiting`).
  static SsoWaitingCardVm _ssoWait(SsoWaitData w) {
    final s = S.current;
    return SsoWaitingCardVm(
      title: s.signInWaitTitle,
      steps: [
        s.signInWaitOpened(w.label),
        if (w.step == SsoWaitStep.session)
          s.signInWaitAccepted(w.label, w.site)
        else
          s.signInWaitIdp(w.label),
        s.signInWaitSession(w.site),
      ].lock,
      current: w.step.index,
      note: s.signInWaitNote(w.site),
      again: s.signInOpenAgain,
      cancel: s.cancel,
    );
  }

  /// An account without a role (boards `SignInNoRole`, `SignInAsked`).
  static NoRolePanelVm _noRole(NoRoleData n) {
    final s = S.current;
    final at = n.askedAt;
    final when = at == null
        ? ''
        : n.sameDay
        ? Formats.clock(at)
        : Formats.dateTime(at);
    final asking =
        n.stage == NoRoleStage.ask ||
        n.stage == NoRoleStage.old ||
        n.stage == NoRoleStage.lost;
    final method = n.method;
    return NoRolePanelVm(
      initials: _initials(n.account),
      account: n.account,
      facts: [
        s.noRoleSignedInWith(method ?? s.noRoleSignedInLocal),
        if (n.groups.isNotEmpty) s.noRoleGroups(groupNames(n.groups)),
      ].join(' · '),
      factsTip: groupsTip(n.groups),
      title: switch (n.stage) {
        NoRoleStage.asked => s.noRoleWaitingTitle,
        NoRoleStage.declined => s.noRoleDeclinedTitle,
        NoRoleStage.ask ||
        NoRoleStage.old ||
        NoRoleStage.lost => s.noRoleTitle(n.site),
      },
      text: switch (n.stage) {
        NoRoleStage.asked => s.noRoleWaitingText(n.site),
        NoRoleStage.declined => s.noRoleDeclinedText(n.site),
        NoRoleStage.ask || NoRoleStage.old || NoRoleStage.lost =>
          method == null
              ? s.noRoleTextLocal(n.site)
              : s.noRoleText(method, n.site),
      },
      card: switch (n.stage) {
        NoRoleStage.ask => null,
        NoRoleStage.asked => NoRoleCardVm(
          title: at == null ? s.noRoleAsked : s.noRoleAskedAt(when),
          text: s.noRoleAskedNext(n.site),
        ),
        NoRoleStage.old => NoRoleCardVm(
          title: s.noRoleOldTitle(when),
          text: s.noRoleOldText(n.site),
          tone: Tone.neutral,
        ),
        NoRoleStage.declined => NoRoleCardVm(
          title: switch (n.declinedBy) {
            final admin? => s.noRoleDeclinedBy(admin),
            null => s.noRoleDeclined,
          },
          text: s.noRoleDeclinedText(n.site),
          tone: Tone.neutral,
        ),
        NoRoleStage.lost => NoRoleCardVm(
          title: s.noRoleLostTitle,
          text: s.noRoleLostText(n.site),
          tone: Tone.bad,
        ),
      },
      messageLabel: asking ? s.noRoleWhy : null,
      ask: switch (n.stage) {
        NoRoleStage.ask => s.noRoleAsk,
        NoRoleStage.old || NoRoleStage.lost => s.noRoleAskAgain,
        NoRoleStage.asked || NoRoleStage.declined => null,
      },
      signOut: s.signOut,
      busy: n.busy,
    );
  }

  /// Two letters of a user: `olena` → `OL`.
  static String _initials(String user) {
    final u = user.trim();
    if (u.isEmpty) {
      return '?';
    }
    final parts = u.split(RegExp(r'[\s._-]+')).where((p) => p.isNotEmpty);
    final two = parts.length > 1
        ? '${parts.first[0]}${parts.elementAt(1)[0]}'
        : u.substring(0, u.length < 2 ? u.length : 2);
    return two.toUpperCase();
  }

  /// What is known while the tree opens (login.md §5).
  static WelcomePanelVm _welcome(WelcomeData w) {
    final s = S.current;
    final role = w.role;
    return WelcomePanelVm(
      title: s.welcomeUser(w.user),
      site: w.site,
      // The preload of the welcome, one line a step; a late one says it
      // goes on after Studio opens.
      steps: [
        for (final (i, label) in [
          for (final step in w.steps)
            switch (step) {
              WelcomeStep.tree => s.preloadTree(w.site),
              WelcomeStep.flows => s.preloadFlows,
              WelcomeStep.blocks => s.preloadBlocks,
              WelcomeStep.links => s.preloadLinks,
              WelcomeStep.sites => s.preloadSites,
            },
        ].indexed)
          if (w.late.contains(i)) s.preloadLater(label) else label,
      ],
      step: w.step,
      late: w.late,
      facts: [
        if (role != null && role.isNotEmpty)
          [
            s.roleOnSite(role, w.site),
            if (w.otherSites.isNotEmpty) s.reachesSites(_list(w.otherSites)),
          ].join(' · '),
        if (w.links > 0) s.linksCount(w.links),
        // Where the roles came from: the groups of the method (which also
        // says how the person signed in), and each role by hand.
        if (w.via case final via?)
          if (w.groupRoles.isEmpty)
            s.noRoleSignedInWith(via)
          else
            s.welcomeRolesFromGroups(_list(w.groupRoles), via),
        for (final h in w.handRoles)
          s.welcomeRoleByHand(
            h.role,
            h.by.replaceFirst('user:', ''),
            switch (h.until) {
              final t? => s.signInUntil(Formats.shortDate(t)),
              null => s.signInNoEnd,
            },
          ),
      ],
    );
  }

  /// The offer after a password log-in (board `UnlockOffer`).
  static UnlockOfferVm _offer(OfferData o) {
    final s = S.current;
    final name = o.method.label;
    final checked = s.unlockOfferChecked(o.site, o.user, o.role);
    final line = s.unlockPolicyLine(o.site, o.maxPerUser);
    if (!o.biometric) {
      return UnlockOfferVm(
        checked: checked,
        glyph: .key,
        title: s.unlockNoBioTitle,
        text: s.unlockNoBioText,
        facts: [
          OfferFactVm(s.unlockNoBioFactRemember),
          OfferFactVm(s.unlockNoBioFactOther, tone: Tone.neutral),
        ],
        policy: line,
        open: s.unlockOpenStudio,
      );
    }
    final faces = o.method.glyph == BiometricGlyph.face;
    return UnlockOfferVm(
      checked: checked,
      glyph: o.method.glyph,
      title: s.unlockOfferTitle(name),
      text: s.unlockOfferText(name, o.site, o.os.device),
      facts: [
        OfferFactVm(s.unlockFactStore(o.user, o.site, o.os.store)),
        OfferFactVm(switch (o.standbyHost) {
          final h? => s.unlockFactStandby(o.site, h),
          null => s.unlockFactSite(o.site),
        }),
        OfferFactVm(
          faces ? s.unlockFactEndsFaces : s.unlockFactEndsFingers,
          tone: Tone.warn,
        ),
        OfferFactVm(switch ((o.via, o.passwordEveryDays)) {
          (final via?, final days?) => s.unlockFactSignIn(o.site, via, days),
          (final via?, null) => s.unlockFactSignInNoDays(o.site, via),
          (null, final days?) => s.unlockFactPassword(o.site, days),
          (null, null) => s.unlockFactFresh(o.site),
        }, tone: Tone.neutral),
      ],
      policy: line,
      use: s.unlockUse(name),
      notNow: s.unlockNotNow,
      dontAsk: s.unlockDontAsk,
      busy: o.busy,
    );
  }

  /// The unlock forms (boards `Unlock`, `UnlockFallback`, `UnlockChanged`,
  /// `UnlockSignedOut`, `UnlockLinux`).
  static UnlockPanelVm _unlock(UnlockData u) {
    final s = S.current;
    final name = u.method.label;
    final glyph = u.method.glyph;
    final faces = glyph == BiometricGlyph.face;
    final where = u.os.device;
    final bio = u.form.biometric;
    final notice = switch (u.form) {
      UnlockForm.fallback => switch (u.fallback) {
        null => null,
        final why => UnlockNoticeVm(
          title: why == FallbackWhy.lockedOut
              ? s.unlockLockoutTitle(name)
              : s.unlockCancelTitle(name),
          // an OpenID Connect account has no password here: its button
          text: switch (u.sso) {
            final m? => s.unlockFallbackSso(m.label, name),
            null => s.unlockFallbackText(name),
          },
        ),
      },
      UnlockForm.changed => UnlockNoticeVm(
        title: s.unlockChangedTitle(name),
        text: faces
            ? s.unlockChangedFaces(where)
            : s.unlockChangedFingers(where),
      ),
      UnlockForm.signedOut => _signedOut(u, name, where),
      UnlockForm.noBiometrics => UnlockNoticeVm(
        title: s.unlockNoneTitle,
        text: u.linux ? s.unlockNoneLinux : s.unlockNoneOther,
        tone: Tone.neutral,
      ),
      UnlockForm.unlock || UnlockForm.checking => null,
    };
    final footer = switch ((u.keyShown, u.tlsSite)) {
      (true, _) => s.unlockKeyIn(
        u.os.store,
        switch (u.keyAdded) {
          final added? => Formats.shortDate(added),
          null => '',
        },
      ),
      (false, final site?) => s.tlsCertificateOf(site),
      (false, null) => '',
    };
    final role = u.role;
    final last = switch (u.lastUsed) {
      final at? => s.unlockLastUsed(
        name,
        Formats.ago(at, nowWord: s.unlockAgoNow),
      ),
      null => s.unlockLastPassword,
    };
    // An OpenID Connect account has no password here: where the card would
    // ask for one, the method's button shows (company-signin.md §1).
    final sso = bio ? null : u.sso;
    return UnlockPanelVm(
      title: bio ? s.unlockWelcomeBack : s.logIn,
      subtitle: bio ? s.unlockToOpen(u.site) : s.unlockLogInTo(u.site),
      notice: notice,
      account: UnlockAccountVm(
        initials: _initials(u.user),
        user: u.user,
        role: role == null ? '' : s.unlockRoleOn(role, u.site),
        host: u.withStandby ? s.unlockPlusStandby(u.host) : u.host,
        tone: u.down ? Tone.bad : Tone.good,
        last: switch ((u.via, u.lastUsed, u.sso)) {
          // a key never used, of an account with no password here
          (final via?, null, _?) => s.unlockViaOnly(via),
          (final via?, _, _) => s.unlockVia(last, via),
          (null, _, _) => last,
        },
      ),
      password: !bio && sso == null,
      sso: switch (sso) {
        final m? => SsoButtonVm(
          id: m.id,
          label: s.signInContinueWith(m.label),
          icon: m.icon,
          down: m.problem == SsoProblem.idpDown,
          busy: m.busy,
          note: switch (m.problem) {
            null => null,
            SsoProblem.idpDown => s.signInIdpDown(u.site, m.label),
            SsoProblem.cancelled => s.signInSsoCancelled,
            SsoProblem.refused => s.signInSsoRefused(u.site, m.label),
            SsoProblem.noAnswer => s.signInSsoNoAnswer(u.site),
          },
        ),
        null => null,
      },
      glyph: glyph,
      unlockLabel: s.unlockWith(name),
      note: u.form == UnlockForm.checking
          ? s.unlockChecking(u.site)
          : s.unlockOrEnter,
      checking: u.form == UnlockForm.checking,
      passwordLabel: s.unlockPasswordFor(u.user),
      reEnable: u.reEnable ? s.unlockReEnable(name) : null,
      usePassword: switch (u.sso) {
        final m? => s.unlockUseSso(m.label),
        null => s.unlockUsePassword,
      },
      another: s.unlockAnother,
      footer: footer,
      version: _version(u.version),
    );
  }

  static UnlockNoticeVm _signedOut(UnlockData u, String name, String where) {
    final s = S.current;
    return switch (u.signedOut) {
      SignedOutWhy.removed => UnlockNoticeVm(
        title: s.unlockRemovedTitle,
        text: switch (u.sso) {
          final m? => s.unlockRemovedSso(where, m.label, name),
          null => s.unlockRemovedText(where, name),
        },
        tone: Tone.bad,
      ),
      // A company account: the gateway counts by its method's
      // `reauth_days` (`/api/info` `sign_in[]`). A gateway older than that
      // field names only the local accounts' `password_every_days`, which
      // is not this account's: then no number.
      SignedOutWhy.passwordDue => switch ((u.sso?.label, u.via)) {
        (final sso?, _) => UnlockNoticeVm(
          title: switch (u.passwordEveryDays) {
            final days? => s.unlockDueCompanyDaysTitle(u.site, sso, days),
            null => s.unlockDueCompanyTitle(u.site, sso),
          },
          text: switch (u.passwordEveryDays) {
            final days? => s.unlockDueSsoDaysNext(days, sso, name),
            null => s.unlockDueSsoNext(sso, u.site, name),
          },
          tone: Tone.bad,
        ),
        (null, final via?) => UnlockNoticeVm(
          title: switch (u.passwordEveryDays) {
            final days? => s.unlockDueCompanyDaysTitle(u.site, via, days),
            null => s.unlockDueCompanyTitle(u.site, via),
          },
          text: switch (u.passwordEveryDays) {
            final days? => s.unlockDueDirDaysNext(days, via, name),
            null => s.unlockDueDirNext(via, u.site, name),
          },
          tone: Tone.bad,
        ),
        (null, null) => switch (u.passwordEveryDays) {
          final days? => UnlockNoticeVm(
            title: s.unlockDueTitle(u.site, days),
            text: s.unlockDueText(days, name),
            tone: Tone.bad,
          ),
          // a company account whose method the gateway no longer offers
          null => UnlockNoticeVm(
            title: s.unlockDuePlainTitle(u.site),
            text: s.unlockDuePlainText(name),
            tone: Tone.bad,
          ),
        },
      },
      SignedOutWhy.passwordChanged => UnlockNoticeVm(
        title: s.unlockPasswordChangedTitle,
        text: s.unlockPasswordChangedText,
        tone: Tone.bad,
      ),
      SignedOutWhy.devicesOff => UnlockNoticeVm(
        title: s.unlockOffTitle(u.site),
        text: switch (u.sso) {
          final m? => s.unlockOffSso(m.label),
          null => s.unlockOffText,
        },
        tone: Tone.bad,
      ),
      SignedOutWhy.unknown || null => UnlockNoticeVm(
        title: s.unlockUnknownTitle(u.site),
        text: switch (u.sso) {
          final m? => s.unlockUnknownSso(where, m.label, name),
          null => s.unlockUnknownText(where, name),
        },
        tone: Tone.bad,
      ),
    };
  }

  /// The panel of found gateways (unlock-discover.md §4).
  static DiscoverPanelVm _discover(DiscoverData d) {
    final s = S.current;
    final where = switch ((d.network, d.subnet)) {
      (null, _) => s.thisNetwork,
      (final n?, null) => n,
      (final n?, final sub?) => '$n ($sub)',
    };
    final range = d.range.value ?? '';
    final port = d.port.value ?? '';
    final n = d.rows.length;
    return DiscoverPanelVm(
      title: d.scanning
          ? (d.probing
                ? s.discoverProbing(range, port)
                : s.discoverLooking(where))
          : d.rows.isEmpty
          ? s.discoverNothing
          : d.probing
          ? s.discoverProbed(n, range)
          : s.discoverFound(n, where),
      scanning: d.scanning,
      rows: [for (final r in d.rows) _row(r)],
      none: d.ended && d.rows.isEmpty
          ? DiscoverNoneVm(
              title: s.discoverNoneTitle(where),
              reasons: [
                DiscoverReasonVm(s.whyMulticast),
                DiscoverReasonVm(
                  d.permission.text,
                  settings: d.settings ? s.openSettings : null,
                ),
                DiscoverReasonVm(s.whyAnnounce, tone: Tone.neutral),
                DiscoverReasonVm(s.whyType, tone: Tone.good),
              ],
              range: FieldVm(
                value: d.range.value,
                onChanged: d.range.onChanged,
                error: range.isEmpty ? null : d.rangeProblem?.text,
              ),
              port: FieldVm(
                value: d.port.value,
                onChanged: d.port.onChanged,
                error: port.isEmpty || !d.portBad ? null : s.portBad,
              ),
            )
          : null,
    );
  }

  static FoundGatewayRowVm _row(FoundRowData r) {
    final s = S.current;
    final problem = r.problem;
    final seen = r.seen.inSeconds;
    return FoundGatewayRowVm(
      id: r.site,
      site: r.site,
      tags: [for (final t in r.tags) FoundTagVm(t.label(r.up), t.tone)],
      hosts: switch (r.standbyHost) {
        final h? => s.hostsWithStandby(r.host, h),
        null => r.host,
      },
      note: switch (problem) {
        final p? => p.text(r.detail, why: r.why),
        null => [
          if (r.version case final v?) s.noteWyrmd(v),
          r.ca.text,
        ].join(' · '),
      },
      noteTone: problem != null
          ? Tone.bad
          : r.fresh
          ? Tone.warn
          : Tone.neutral,
      dot: problem != null
          ? Tone.bad
          : r.fresh
          ? Tone.warn
          : Tone.good,
      seen: seen < 2 ? s.seenNow : s.seenAgo('$seen'),
      selected: r.selected,
      enabled: r.enabled,
    );
  }

  /// The certificate check of a found gateway (spec §4, *Trust*).
  static TrustCardVm _trust(TrustData t) {
    final s = S.current;
    return TrustCardVm(
      title: s.trustTitle(t.site),
      why: s.trustWhy(t.site),
      code: t.code,
      where: s.trustWhere(fingerprintCommand),
      command: fingerprintCommand,
      trust: s.trustMatches(t.site),
      refused: switch (t.refused) {
        null => null,
        TrustRefused.changed => s.trustRefusedChanged,
        TrustRefused.mismatch => s.trustRefusedMismatch,
        TrustRefused.chain => s.trustRefusedChain(t.host),
        TrustRefused.noAnswer => s.trustRefusedNoAnswer,
      },
      busy: t.busy,
    );
  }
}
