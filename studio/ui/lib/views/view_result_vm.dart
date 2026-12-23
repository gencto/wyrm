import 'package:equatable/equatable.dart';
import 'package:localization/localization.dart';

/// What the last action of a view did, as the views lab says it under the
/// stage. The words are resolved here, in the viewer's language.
sealed class ViewResultVm extends Equatable {
  const ViewResultVm();

  /// The sentence shown.
  String get text;
}

/// A value [shown] was written to [key].
final class ViewWroteVm extends ViewResultVm {
  const ViewWroteVm({required this.key, required this.shown});

  final String key;
  final String shown;

  @override
  String get text => S.current.viewsResultWrote(shown, key);

  @override
  List<Object?> get props => [key, shown];
}

/// [action] ran on [key]; [answer] is the first row of its answer.
final class ViewRanVm extends ViewResultVm {
  const ViewRanVm({required this.key, required this.action, this.answer});

  final String key;
  final String action;
  final String? answer;

  @override
  String get text => switch (answer) {
    final a? => S.current.viewsResultRanAnswer(action, key, a),
    null => S.current.viewsResultRan(action, key),
  };

  @override
  List<Object?> get props => [key, action, answer];
}

/// The view asked to open [page], which the project does not have.
final class ViewNoPageVm extends ViewResultVm {
  const ViewNoPageVm({required this.page});

  final String page;

  @override
  String get text => S.current.viewsResultNoPage(page);

  @override
  List<Object?> get props => [page];
}

/// `wyrm.open` gave [page] a parameter it does not take.
final class ViewBadParamVm extends ViewResultVm {
  const ViewBadParamVm({required this.page});

  final String page;

  @override
  String get text => S.current.viewsResultBadParam(page);

  @override
  List<Object?> get props => [page];
}
