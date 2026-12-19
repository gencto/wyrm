import 'package:async_redux/async_redux.dart';

import '../../app_state.dart';
import '../../site/actions/save_answers_action.dart';
import 'answer_cache.dart';

/// A write of the answers kept is due: one action writes the site on
/// screen.
class AnswerCacheDispatcher implements AnswerCacheServiceListener {
  AnswerCacheDispatcher({required this._store});

  final Store<AppState> _store;

  @override
  void onSaveDue() => _store.dispatch(SaveAnswersAction());
}
