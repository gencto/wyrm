import 'package:equatable/equatable.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';

import '../buttons/sso_button.dart';
import '../indicators/refusal_reason.dart';
import '../indicators/unlock_method.dart';
import '../pages/log_in_data.dart';
import 'lock_overlay.dart';

export 'lock_overlay.dart'
    show LockSsoAgain, LockSsoCancel, LockSsoStart, LockSsoTap;

/// Why the lock is still on after a try.
sealed class LockProblem extends Equatable {
  const LockProblem();

  /// The gateway refused the password.
  const factory LockProblem.wrongPassword() = LockWrongPassword;

  /// A refusal the gateway named.
  const factory LockProblem.refused(RefusalReason reason) = LockRefused;

  /// A refusal it did not name: its message as it is.
  const factory LockProblem.said(String text) = LockSaid;

  String get text => switch (this) {
    LockWrongPassword() => S.current.lockWrongPassword,
    LockRefused(:final reason) => S.current.lockRefused(reason.text),
    LockSaid(:final text) => text,
  };
}

final class LockWrongPassword extends LockProblem {
  const LockWrongPassword();
  @override
  List<Object?> get props => const [];
}

final class LockRefused extends LockProblem {
  const LockRefused(this.reason);
  final RefusalReason reason;
  @override
  List<Object?> get props => [reason];
}

final class LockSaid extends LockProblem {
  const LockSaid(this.text);
  @override
  final String text;
  @override
  List<Object?> get props => [text];
}

/// The idle lock as typed values (ADR 0050 §1.4, board `UnlockLock`).
final class LockScreenVm extends Equatable {
  const LockScreenVm({
    required this.user,
    required this.site,
    required this.lockAfter,
    required this.method,
    this.kept = 0,
    this.problem,
    this.checking = false,
    this.passwordOnly = false,
    this.sso,
  });

  final String user;
  final String site;

  /// The idle minutes it locked after.
  final int lockAfter;
  final UnlockMethod method;

  /// The changes waiting in *Review and apply*.
  final int kept;
  final LockProblem? problem;

  /// The key or the password is being checked.
  final bool checking;

  /// No key here (or it stopped working): the password at once.
  final bool passwordOnly;

  /// The OpenID Connect method of the session's account: it has no
  /// password here, so its button stands where the password would be.
  final SsoMethodData? sso;

  @override
  List<Object?> get props => [
    sso,
    user,
    site,
    lockAfter,
    method,
    kept,
    problem,
    checking,
    passwordOnly,
  ];
}

/// The idle lock over [child] from typed values: it words them and draws
/// them with [LockOverlay]; null [vm] is a Studio that is not locked.
class LockScreen extends StatelessWidget {
  const LockScreen({
    required this.child,
    this.vm,
    this.onUnlock,
    this.onPassword,
    this.onSso,
    this.onLogOut,
    this.onActivity,
    super.key,
  });

  final Widget child;
  final LockScreenVm? vm;

  /// The key; null when there is none.
  final VoidCallback? onUnlock;
  final ValueChanged<String>? onPassword;

  /// The button of [LockScreenVm.sso], and *Open the browser again* and
  /// *Cancel* while that sign-in runs.
  final ValueChanged<LockSsoTap>? onSso;
  final VoidCallback? onLogOut;
  final VoidCallback? onActivity;

  @override
  Widget build(BuildContext context) => LockOverlay(
    card: switch (vm) {
      final v? => _card(v),
      null => null,
    },
    onUnlock: onUnlock,
    onPassword: onPassword,
    onSso: onSso,
    onLogOut: onLogOut,
    onActivity: onActivity,
    child: child,
  );

  static LockCardVm _card(LockScreenVm v) {
    final s = S.current;
    return LockCardVm(
      title: s.lockTitle,
      text: s.lockText(v.user, v.site, v.lockAfter),
      glyph: v.method.glyph,
      unlockLabel: s.unlockWith(v.method.label),
      kept: v.kept == 0 ? null : s.lockKept(v.kept),
      usePassword: switch (v.sso) {
        final m? => s.unlockUseSso(m.label),
        null => s.unlockUsePassword,
      },
      sso: switch (v.sso) {
        final m? => SsoButtonVm(
          id: m.id,
          label: s.signInContinueWith(m.label),
          icon: m.icon,
          down: m.problem == SsoProblem.idpDown,
          busy: m.busy,
          note: switch (m.problem) {
            null => null,
            SsoProblem.idpDown => s.signInIdpDown(v.site, m.label),
            SsoProblem.cancelled => s.signInSsoCancelled,
            SsoProblem.refused => s.signInSsoRefused(v.site, m.label),
            SsoProblem.noAnswer => s.signInSsoNoAnswer(v.site),
          },
        ),
        null => null,
      },
      ssoWait: switch (v.sso) {
        final m? when m.waiting => LockSsoWaitVm(
          text: s.lockSsoWaiting(m.label),
          again: m.canReopen ? s.signInOpenAgain : null,
          cancel: s.cancel,
        ),
        final m? when m.busy => LockSsoWaitVm(
          text: s.lockSsoStarting(m.label),
          cancel: s.cancel,
        ),
        _ => null,
      },
      logOut: s.logOut,
      passwordLabel: s.unlockPasswordFor(v.user),
      unlock: s.lockUnlock,
      error: v.problem?.text,
      checking: v.checking,
      passwordOnly: v.passwordOnly,
    );
  }
}
