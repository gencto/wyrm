import 'package:freezed_annotation/freezed_annotation.dart';

import 'call_refusal.dart';

part 'apply_refusal.freezed.dart';

/// Why the last apply of the staged changes stopped; the change it stopped
/// at and the ones after it are still staged. Kept for the review drawer
/// (`changes.message`); `ui` says it.
@freezed
sealed class ApplyRefusal with _$ApplyRefusal {
  /// The broker refused the call, with a status ([refusal]).
  const factory ApplyRefusal.refused(CallRefusal refusal) = ApplyRefusalRefused;

  /// The call was answered, and [action] on [key] itself said it did not
  /// succeed (`{success: false, message}`): there is no wire status, only
  /// the action's own words ([message]; empty when it sent none).
  const factory ApplyRefusal.said({
    required String key,
    required String action,
    @Default('') String message,
  }) = ApplyRefusalSaid;
}
