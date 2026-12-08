import 'package:equatable/equatable.dart';
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../buttons/button.dart';
import '../indicators/groups_tip.dart';
import '../models/tone.dart';
import '../theme/extensions/colors.dart';
import '../theme/radii.dart';
import '../theme/sizes.dart';
import '../theme/spacing.dart';
import '../theme/typography.dart';

/// The card under the title once a request exists: its [title] (`✓ Asked
/// at 05:22`, `Declined by admin`) and what happens next.
final class NoRoleCardVm extends Equatable {
  const NoRoleCardVm({
    required this.title,
    required this.text,
    this.tone = Tone.good,
  });

  final String title;
  final String text;

  /// `good` (teal: asked), `neutral` (grey: declined), `bad` (coral: the
  /// answer cannot be read).
  final Tone tone;

  @override
  List<Object?> get props => [title, text, tone];
}

/// What [NoRolePanel] says, worded (company-signin.md §1, *No role*).
final class NoRolePanelVm extends Equatable {
  const NoRolePanelVm({
    required this.initials,
    required this.account,
    required this.facts,
    required this.title,
    required this.text,
    required this.signOut,
    this.factsTip,
    this.card,
    this.messageLabel,
    this.ask,
    this.busy = false,
  });

  /// The account card: two letters, the name, and how it signed in with
  /// the groups the company sent.
  final String initials;
  final String account;
  final String facts;

  /// The tooltip of [facts]: the company's group names whole.
  final String? factsTip;

  final String title;
  final String text;

  /// The asked, declined or failed card; null before a request.
  final NoRoleCardVm? card;

  /// The label of the message field; null hides the field and [ask].
  final String? messageLabel;

  /// `Ask for access` or `Ask again`; null hides the button.
  final String? ask;
  final String signOut;

  /// The request is being sent.
  final bool busy;

  @override
  List<Object?> get props => [
    initials,
    account,
    facts,
    factsTip,
    title,
    text,
    card,
    messageLabel,
    ask,
    signOut,
    busy,
  ];
}

/// The log-in page of an account the gateway knows and gave no role
/// (boards `SignInNoRole`, `SignInAsked`): the account card, a title
/// (22/600) with one paragraph, then either the message (three lines, at
/// most [maxMessage] characters) with `Ask for access` and `Sign out`, or
/// the card of the request with `Sign out`.
///
/// The message is the panel's own draft: it leaves with [onAsk] only.
class NoRolePanel extends StatefulWidget {
  const NoRolePanel({
    required this.vm,
    required this.onAsk,
    required this.onSignOut,
    super.key,
  });

  /// What the gateway takes of a message.
  static const maxMessage = 500;

  final NoRolePanelVm vm;

  /// The message as typed.
  final ValueChanged<String> onAsk;
  final VoidCallback onSignOut;

  @override
  State<NoRolePanel> createState() => _NoRolePanelState();
}

class _NoRolePanelState extends State<NoRolePanel> {
  final _message = TextEditingController();

  @override
  void dispose() {
    _message.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final vm = widget.vm;
    final ask = vm.ask;
    return Column(
      crossAxisAlignment: .stretch,
      spacing: AppSpacing.md,
      children: [
        _account(c),
        Column(
          crossAxisAlignment: .stretch,
          spacing: AppSpacing.cardLines,
          children: [
            Semantics(
              header: true,
              child: Text(
                vm.title,
                style: TextStyle(
                  fontSize: FontSizes.lockTitle,
                  fontWeight: .w600,
                  color: c.text1,
                ),
              ),
            ),
            Text(
              vm.text,
              style: TextStyle(
                fontSize: FontSizes.lg,
                height: LineHeights.prose,
                color: c.text3,
              ),
            ),
          ],
        ),
        if (vm.card case final card?) _card(c, card),
        if (vm.messageLabel case final label?) _field(c, label),
        Row(
          spacing: AppSpacing.signInWays,
          children: [
            if (ask != null)
              Expanded(
                child: Button.primary(
                  label: ask,
                  onPressed: vm.busy ? null : () => widget.onAsk(_message.text),
                  expand: true,
                  size: .commit,
                  fontSize: FontSizes.xl,
                ),
              ),
            if (ask == null)
              Expanded(
                child: Button.secondary(
                  label: vm.signOut,
                  onPressed: widget.onSignOut,
                  expand: true,
                  size: .commit,
                ),
              )
            else
              Button.secondary(
                label: vm.signOut,
                onPressed: widget.onSignOut,
                size: .commit,
              ),
          ],
        ),
      ],
    );
  }

  Widget _account(AppColors c) => Container(
    padding: Insets.notice,
    decoration: BoxDecoration(
      color: c.ground1,
      borderRadius: Radii.panel,
      border: .all(color: c.line1),
    ),
    child: Row(
      spacing: AppSpacing.md,
      children: [
        Container(
          width: AppSizes.avatar,
          height: AppSizes.avatar,
          alignment: .center,
          decoration: BoxDecoration(color: c.ground4, shape: .circle),
          child: Text(
            widget.vm.initials,
            style: TextStyle(
              fontSize: FontSizes.lg,
              fontWeight: .w600,
              color: c.text2,
            ),
          ),
        ),
        Expanded(
          child: Column(
            crossAxisAlignment: .start,
            spacing: AppSpacing.accountLines,
            children: [
              Text(
                widget.vm.account,
                maxLines: 1,
                overflow: .ellipsis,
                style: TextStyle(
                  fontSize: FontSizes.xl,
                  fontWeight: .w600,
                  color: c.text1,
                ),
              ),
              withGroupsTip(
                widget.vm.factsTip,
                Text(
                  widget.vm.facts,
                  style: TextStyle(fontSize: FontSizes.sm, color: c.text4),
                ),
              ),
            ],
          ),
        ),
      ],
    ),
  );

  Widget _card(AppColors c, NoRoleCardVm card) {
    final (border, fill, ink) = switch (card.tone) {
      .good => (c.goodLine, c.goodTint, c.good),
      .bad => (c.badLine, c.refusalFill, c.badText),
      _ => (c.line2, c.ground1, c.text2),
    };
    return Semantics(
      container: true,
      liveRegion: true,
      child: Container(
        padding: Insets.notice,
        decoration: BoxDecoration(
          color: fill,
          borderRadius: Radii.card,
          border: .all(color: border),
        ),
        child: Column(
          crossAxisAlignment: .stretch,
          spacing: AppSpacing.cardLines,
          children: [
            Text(
              card.title,
              style: TextStyle(fontSize: FontSizes.lg, color: ink),
            ),
            Text(
              card.text,
              style: TextStyle(
                fontSize: FontSizes.md,
                height: LineHeights.body,
                color: c.text3,
              ),
            ),
          ],
        ),
      ),
    );
  }

  Widget _field(AppColors c, String label) {
    OutlineInputBorder box(Color color) => OutlineInputBorder(
      borderRadius: Radii.card,
      borderSide: BorderSide(color: color),
    );
    return Column(
      crossAxisAlignment: .stretch,
      spacing: AppSpacing.sm,
      children: [
        Text(
          label,
          style: TextStyle(fontSize: FontSizes.md, color: c.text2),
        ),
        Semantics(
          label: label,
          child: TextField(
            controller: _message,
            enabled: !widget.vm.busy,
            minLines: AppSizes.messageLines,
            maxLines: AppSizes.messageLines,
            inputFormatters: [
              LengthLimitingTextInputFormatter(NoRolePanel.maxMessage),
            ],
            style: TextStyle(
              fontFamily: AppFonts.sans,
              fontSize: FontSizes.lg,
              color: c.text1,
            ),
            cursorColor: c.ember,
            decoration: InputDecoration(
              isDense: true,
              filled: true,
              fillColor: c.ground2,
              contentPadding: Insets.messageBox,
              border: box(c.line2),
              enabledBorder: box(c.line2),
              disabledBorder: box(c.line1),
              focusedBorder: box(c.ember),
            ),
          ),
        ),
      ],
    );
  }
}
