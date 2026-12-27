import 'package:equatable/equatable.dart';
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../alerts/unlock_notice.dart';
import '../buttons/log_in_button.dart';
import '../buttons/sso_button.dart';
import '../buttons/text_link.dart';
import '../forms/base_form.dart';
import '../indicators/step_title.dart';
import '../inputs/boxed_form_field.dart';
import '../inputs/check_row.dart';
import '../models/value_changed.dart';
import '../theme/extensions/colors.dart';
import '../theme/sizes.dart';
import '../theme/spacing.dart';
import '../theme/typography.dart';
import 'rise.dart';
import 'shake.dart';

/// The account the key is for (board `Unlock`).
final class UnlockAccountVm extends Equatable {
  const UnlockAccountVm({
    required this.initial,
    required this.user,
    required this.last,
  });

  /// The first letter of the user.
  final String initial;

  /// `olena · engineer`, or the name alone before the role is known.
  final String user;

  /// `last today at 08:12`, `password · via CORP`.
  final String last;

  @override
  List<Object?> get props => [initial, user, last];
}

/// The log-in page while a device key is in play (boards `Unlock`,
/// `UnlockFallback`, `UnlockChanged`, `UnlockSignedOut`, `UnlockLinux`),
/// resolved.
final class UnlockPanelVm extends Equatable {
  const UnlockPanelVm({
    required this.title,
    required this.lead,
    required this.account,
    required this.unlockLabel,
    required this.checkingLabel,
    required this.passwordLabel,
    required this.another,
    this.notice,
    this.password = false,
    this.checking = false,
    this.reEnable,
    this.sso,
  });

  /// `Welcome back` / `Log in`.
  final String title;

  /// `All that is left is to confirm it is you.`
  final String lead;
  final UnlockNoticeVm? notice;
  final UnlockAccountVm account;

  /// The password form instead of the unlock button.
  final bool password;

  /// The company sign-in button instead of the unlock button, for an
  /// account that signs in with OpenID Connect (ADR 0060): it has no
  /// password here.
  final SsoButtonVm? sso;

  /// `Open with <name>`.
  final String unlockLabel;

  /// `Checking the key with <site>…`, in the button while [checking].
  final String checkingLabel;

  /// The gateway checks the key.
  final bool checking;

  /// `Password for <user>`.
  final String passwordLabel;

  /// `Turn <name> on again after I log in`; null hides it.
  final String? reEnable;

  /// `Another way to log in`.
  final String another;

  @override
  List<Object?> get props => [
    title,
    lead,
    notice,
    account,
    password,
    sso,
    unlockLabel,
    checkingLabel,
    checking,
    passwordLabel,
    reEnable,
    another,
  ];
}

/// The unlock form: the title, the broker, the notice, the account, the
/// unlock button (or the password for the same user) and the link to the
/// other ways. Enter unlocks while the unlock button shows.
class UnlockPanel extends StatefulWidget {
  const UnlockPanel({
    required this.vm,
    required this.broker,
    required this.passwordField,
    required this.onUnlock,
    required this.onLogIn,
    required this.onAnother,
    this.onSso,
    this.reEnableField,
    this.busy = false,
    this.wrong = false,
    super.key,
  });

  final UnlockPanelVm vm;

  /// The card of the broker the key is for, over the account.
  final Widget broker;
  final FieldVm<String?> passwordField;
  final FieldVm<bool>? reEnableField;

  /// Null while the key cannot be tried (no answer from the gateway).
  final VoidCallback? onUnlock;
  final VoidCallback onLogIn;
  final VoidCallback onAnother;

  /// The company sign-in button: its method's id.
  final ValueChanged<String>? onSso;

  /// A password log-in is in flight.
  final bool busy;

  /// The gateway refused the password.
  final bool wrong;

  @override
  State<UnlockPanel> createState() => _UnlockPanelState();
}

class _UnlockPanelState extends State<UnlockPanel> {
  final _focus = FocusNode(debugLabel: 'unlock');

  @override
  void dispose() {
    _focus.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final vm = widget.vm;
    final body = Column(
      crossAxisAlignment: .stretch,
      spacing: AppSpacing.logInBlocks,
      children: [
        Rise(
          child: StepTitle(title: vm.title, lead: vm.lead),
        ),
        Rise(order: 1, child: widget.broker),
        if (vm.notice case final n?) Rise(child: UnlockNotice(vm: n)),
        Rise(order: 1, child: _Account(vm: vm.account)),
        if (vm.sso case final sso?)
          Rise(
            order: 2,
            child: SsoButton(
              vm: sso,
              onPressed: switch (widget.onSso) {
                final on? => () => on(sso.id),
                null => null,
              },
            ),
          )
        else if (vm.password)
          Rise(order: 2, child: _password(context))
        else
          Rise(
            order: 2,
            child: Semantics(
              liveRegion: true,
              child: LogInButton(
                label: vm.unlockLabel,
                busyLabel: vm.checkingLabel,
                busy: vm.checking,
                onPressed: widget.onUnlock,
              ),
            ),
          ),
        Rise(
          order: 3,
          child: Align(
            alignment: .centerLeft,
            child: TextLink(label: vm.another, onTap: widget.onAnother),
          ),
        ),
      ],
    );
    if (vm.password || vm.sso != null) {
      return body;
    }
    return CallbackShortcuts(
      bindings: {
        const SingleActivator(LogicalKeyboardKey.enter): () =>
            widget.onUnlock?.call(),
        const SingleActivator(LogicalKeyboardKey.numpadEnter): () =>
            widget.onUnlock?.call(),
      },
      child: Focus(autofocus: true, focusNode: _focus, child: body),
    );
  }

  Widget _password(BuildContext context) {
    final c = context.colors;
    final vm = widget.vm;
    return BaseForm(
      builder: (context, form) {
        void submit() {
          if (!widget.busy && form.validateAndSave()) {
            widget.onLogIn();
          }
        }

        return Column(
          crossAxisAlignment: .stretch,
          spacing: AppSpacing.logInFields,
          children: [
            Shake(
              trigger: widget.wrong ? true : null,
              child: BoxedFormField(
                vm: widget.passwordField,
                label: vm.passwordLabel,
                obscure: true,
                alert: widget.wrong,
                border: c.emberLine,
                keyboardType: .visiblePassword,
                autofillHints: const [AutofillHints.password],
                textInputAction: .done,
                onSubmitted: (_) => submit(),
              ),
            ),
            if (vm.reEnable case final label?)
              if (widget.reEnableField case final f?)
                CheckRow(vm: f, label: label),
            LogInButton(onPressed: submit, busy: widget.busy),
          ],
        );
      },
    );
  }
}

/// The account, without a box: the first letter in a ring, the name with
/// the role, and when the key last opened it.
class _Account extends StatelessWidget {
  const _Account({required this.vm});

  final UnlockAccountVm vm;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    return Row(
      spacing: AppSpacing.broker,
      children: [
        ExcludeSemantics(
          child: Container(
            width: AppSizes.avatar,
            height: AppSizes.avatar,
            decoration: BoxDecoration(
              color: c.emberTint,
              shape: .circle,
              border: .all(color: c.emberLine),
            ),
            alignment: .center,
            child: Text(
              vm.initial,
              style: TextStyle(
                fontSize: FontSizes.lg,
                fontWeight: .w600,
                color: c.emberSoft,
              ),
            ),
          ),
        ),
        // Which account the key opens is never cut: it wraps.
        Expanded(
          child: Column(
            crossAxisAlignment: .start,
            spacing: AppSpacing.accountLines,
            children: [
              Text(
                vm.user,
                style: TextStyle(
                  fontSize: FontSizes.lead,
                  fontWeight: .w600,
                  color: c.text1,
                ),
              ),
              Text(
                vm.last,
                style: TextStyle(fontSize: FontSizes.sm, color: c.text4),
              ),
            ],
          ),
        ),
      ],
    );
  }
}
