import 'package:freezed_annotation/freezed_annotation.dart';

import 'sign_in_mark.dart';
import 'sign_in_method_kind.dart';

part 'sign_in_method.freezed.dart';

/// One company sign-in method a gateway offers on its log-in page
/// (`/api/info` `sign_in`, ADR 0060): a browser button ([kind] `oidc`) or
/// a directory beside the local accounts in the switch (`ldap`).
@freezed
abstract class SignInMethod with _$SignInMethod {
  const factory SignInMethod({
    /// The method's id on the gateway: what a log-in names.
    required String id,
    required SignInMethodKind kind,

    /// The administrator's name for it (`Microsoft`, `Plant directory`).
    required String label,

    /// The mark drawn beside the label.
    required SignInMark mark,

    /// Every how many days a device key of this method's people needs a
    /// full sign-in; null when the gateway does not say (one older than
    /// `reauth_days` in `/api/info`).
    int? reauthDays,
  }) = _SignInMethod;
}
