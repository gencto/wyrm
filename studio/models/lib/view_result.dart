import 'package:freezed_annotation/freezed_annotation.dart';

part 'view_result.freezed.dart';

/// What the last action of a view did (docs/design/specs/genui-views.md
/// §3.1), as data: `ui` says it in the viewer's language.
@freezed
sealed class ViewResult with _$ViewResult {
  /// `wyrm.set` wrote [shown] (the value as the view names it) to [key].
  const factory ViewResult.wrote({
    required String key,
    required String shown,
  }) = ViewResultWrote;

  /// `wyrm.invoke` ran [action] on [key]; [answer] is the first row of its
  /// answer as text, null when it answered no row.
  const factory ViewResult.ran({
    required String key,
    required String action,
    String? answer,
  }) = ViewResultRan;

  /// `wyrm.open` named [page], which the project does not have.
  const factory ViewResult.noPage({required String page}) = ViewResultNoPage;

  /// `wyrm.open` gave [page] a parameter it does not take: not a plain key
  /// under the node the page declares for it.
  const factory ViewResult.badParam({required String page}) =
      ViewResultBadParam;
}
