import 'package:equatable/equatable.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';

import '../buttons/button.dart';
import '../inputs/boxed_form_field.dart';
import '../models/value_changed.dart';
import '../theme/extensions/colors.dart';
import 'way_card.dart';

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
  });

  final String host;
  final AccessTokenNote note;

  /// The gateway is being asked with the token.
  final bool busy;

  @override
  List<Object?> get props => [host, note, busy];
}

/// A service token as it was typed. Its [toString] leaves both texts out.
final class AccessTokenDraft {
  const AccessTokenDraft({required this.id, required this.secret});

  final String id;
  final String secret;

  @override
  String toString() => 'AccessTokenDraft';
}

/// The amber card of a broker behind Cloudflare Access
/// (docs/design/specs/login.md §6): whose token it is, the client ID and the
/// secret, and `Keep and go on`; beside it `Forget the token` once Access
/// refused the kept one.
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
  /// How every client ID ends.
  static const _idHint = '….access';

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
    final s = S.current;
    final vm = widget.vm;
    final prose = WayCard.prose(context);
    return WayCard(
      title: s.accessTokenTitle,
      actions: [
        Button.primary(
          label: s.accessTokenKeep,
          onPressed: _keep,
          size: .field,
        ),
        if (vm.note == AccessTokenNote.refused)
          Button.secondary(
            label: s.accessTokenForget,
            onPressed: vm.busy ? null : widget.onForget,
            size: .field,
          ),
      ],
      children: [
        Text(s.accessTokenWhy, style: prose),
        BoxedFormField(
          vm: FieldVm(
            value: _id,
            onChanged: (v) => setState(() => _id = v),
            enabled: !vm.busy,
          ),
          label: s.accessTokenId,
          mono: true,
          hint: _idHint,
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
          Text(wrong, style: prose.copyWith(color: context.colors.badText)),
      ],
    );
  }
}
