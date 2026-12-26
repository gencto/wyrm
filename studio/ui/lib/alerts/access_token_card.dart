import 'package:equatable/equatable.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';

import '../buttons/button.dart';
import '../inputs/boxed_form_field.dart';
import '../models/value_changed.dart';
import '../theme/extensions/colors.dart';
import '../theme/radii.dart';
import '../theme/spacing.dart';
import '../theme/typography.dart';

/// What the card says besides its two fields.
enum AccessTokenNote {
  /// No token is kept yet.
  none,

  /// Access refused the kept token.
  refused,

  /// What was typed is no client ID and secret.
  invalid;

  /// Null: nothing went wrong.
  String? get text => switch (this) {
    none => null,
    refused => S.current.accessTokenRefused,
    invalid => S.current.accessTokenInvalid,
  };
}

/// The gateway that Cloudflare Access hides (ADR 0080).
final class AccessTokenCardVm extends Equatable {
  const AccessTokenCardVm({
    required this.host,
    this.note = AccessTokenNote.none,
    this.busy = false,
    this.blocks = false,
  });

  final String host;
  final AccessTokenNote note;

  /// The gateway is being asked with the token.
  final bool busy;

  /// No other gateway of the field answers: until the token passes, the
  /// page offers no way to sign in.
  final bool blocks;

  @override
  List<Object?> get props => [host, note, busy, blocks];
}

/// A service token as it was typed. Its [toString] leaves both texts out.
final class AccessTokenDraft {
  const AccessTokenDraft({required this.id, required this.secret});

  final String id;
  final String secret;

  @override
  String toString() => 'AccessTokenDraft';
}

/// The amber card under the gateway field when Cloudflare Access answered in
/// the gateway's place (docs/design/specs/login.md §6): why, the client ID
/// and the secret of a service token, and `Keep and try again`; beside it
/// `Forget the token` once Access refused the kept one.
///
/// The two texts are the card's own draft: they leave with [onKeep] only.
class AccessTokenCard extends StatefulWidget {
  const AccessTokenCard({
    required this.vm,
    required this.onKeep,
    required this.onForget,
    super.key,
  });

  final AccessTokenCardVm vm;
  final ValueChanged<AccessTokenDraft> onKeep;
  final VoidCallback onForget;

  @override
  State<AccessTokenCard> createState() => _AccessTokenCardState();
}

class _AccessTokenCardState extends State<AccessTokenCard> {
  String? _id;
  String? _secret;

  VoidCallback? get _keep => switch ((_id, _secret)) {
    (final id?, final secret?) when !widget.vm.busy => () => widget.onKeep(
      AccessTokenDraft(id: id, secret: secret),
    ),
    _ => null,
  };

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final s = S.current;
    final vm = widget.vm;
    final small = TextStyle(
      fontSize: FontSizes.sm,
      height: LineHeights.body,
      color: c.text4,
    );
    return Semantics(
      container: true,
      liveRegion: true,
      child: Container(
        padding: Insets.notice,
        decoration: BoxDecoration(
          color: c.noticeFill,
          borderRadius: Radii.panel,
          border: .all(color: c.noticeLine),
        ),
        child: Column(
          crossAxisAlignment: .stretch,
          spacing: AppSpacing.md,
          children: [
            Text(
              s.accessTokenTitle(vm.host),
              style: TextStyle(fontSize: FontSizes.lg, color: c.warn),
            ),
            Text(
              s.accessTokenWhy,
              style: TextStyle(
                fontSize: FontSizes.md,
                height: LineHeights.body,
                color: c.text2,
              ),
            ),
            BoxedFormField(
              vm: FieldVm(
                value: _id,
                onChanged: (v) => setState(() => _id = v),
                enabled: !vm.busy,
              ),
              label: s.accessTokenId,
              mono: true,
              textInputAction: .next,
            ),
            BoxedFormField(
              vm: FieldVm(
                value: _secret,
                onChanged: (v) => setState(() => _secret = v),
                enabled: !vm.busy,
              ),
              label: s.accessTokenSecret,
              obscure: true,
              textInputAction: .done,
              onSubmitted: (_) => _keep?.call(),
            ),
            if (vm.note.text case final wrong?)
              Text(
                wrong,
                style: TextStyle(
                  fontSize: FontSizes.md,
                  height: LineHeights.body,
                  color: c.badText,
                ),
              ),
            Text(s.accessTokenKept(vm.host), style: small),
            Row(
              spacing: AppSpacing.signInWays,
              children: [
                Expanded(
                  child: Button.primary(
                    label: s.accessTokenKeep,
                    onPressed: _keep,
                    expand: true,
                    size: .commit,
                  ),
                ),
                if (vm.note == AccessTokenNote.refused)
                  Button.secondary(
                    label: s.accessTokenForget,
                    onPressed: vm.busy ? null : widget.onForget,
                    size: .commit,
                  ),
              ],
            ),
          ],
        ),
      ),
    );
  }
}
