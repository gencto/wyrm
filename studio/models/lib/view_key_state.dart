import 'package:freezed_annotation/freezed_annotation.dart';
import 'package:wyrm_core/wyrm_core.dart';

part 'view_key_state.freezed.dart';

/// What the broker said about a key a view reads
/// (docs/design/specs/genui-views.md §4): its `~meta` answered, a status
/// refused it, or the call failed without one.
@freezed
sealed class ViewKeyState with _$ViewKeyState {
  /// The key exists and its `~meta` answered.
  const factory ViewKeyState.ok() = ViewKeyStateOk;

  /// The broker refused the key with [status] (`not_found`,
  /// `permission_denied`, …).
  const factory ViewKeyState.refused(StatusCode status) = ViewKeyStateRefused;

  /// The call failed without a status (the session, the network).
  const factory ViewKeyState.failed() = ViewKeyStateFailed;
}
