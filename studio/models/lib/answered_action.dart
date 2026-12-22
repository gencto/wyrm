import 'package:freezed_annotation/freezed_annotation.dart';

part 'answered_action.freezed.dart';

/// A staged action that the last apply ran and that answered something
/// worth showing: [action] of the node [key]. Its answer is kept where a
/// run-now action keeps its own (`nodes.answers`); the review drawer lists
/// it with `Show` (`changes.answered`).
@freezed
abstract class AnsweredAction with _$AnsweredAction {
  const factory AnsweredAction({
    required String key,
    required String action,
  }) = _AnsweredAction;
}
