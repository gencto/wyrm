import 'package:async_redux/async_redux.dart';
import 'package:models/error_kind.dart';
import 'package:models/view_action_kind.dart';
import 'package:models/view_result.dart';
import 'package:wyrm_client/wyrm_client.dart' show Value;

import '../../../wyrm/calls.dart';
import '../../../wyrm/decode/view_command.dart';
import '../../../wyrm/failures.dart';
import '../../app_state.dart';
import '../../common/action.dart';
import 'open_view_page_action.dart';

/// One action of a surface, after the viewer confirmed it
/// (docs/design/specs/genui-views.md §3.1): `wyrm.set {key, value}`,
/// `wyrm.invoke {key, action, args?}` or `wyrm.open {page, params}`. The
/// call is made with the viewer's session; a refusal is an error of
/// docs/design/specs/errors.md like any other write.
class RunViewAction extends Action with WaitingAction, NonReentrant {
  RunViewAction(this.name, this.context);

  final String name;

  /// The event's context as genui hands it over, read once in [reduce]
  /// ([viewCommandOf]).
  final Map<String, Object?> context;

  /// The rows a `wyrm.invoke` answered, once it is done.
  List<Value> answer = const [];

  @override
  Action again() => RunViewAction(name, context);

  @override
  Future<AppState?> reduce() async {
    final command = viewCommandOf(name, context);
    if (views.readOnly && command is! ViewOpenCommand) {
      throw StudioException.said(
        ErrorKind.studio,
        'This view may not set values or run actions.',
        write: true,
      );
    }
    switch (command) {
      case ViewCommandIncomplete(kind: ViewActionKind.set):
        throw StudioException.said(
          ErrorKind.studio,
          'The view names no key or no value to write.',
          call: const .known(.set),
          write: true,
        );
      case ViewSetCommand(:final key, :final value, :final shown):
        await call(
          const .known(.set),
          key,
          () => deps.wyrm.set(key, value),
          write: true,
        );
        return state.copyWith.views(
          result: ViewResult.wrote(key: key, shown: shown),
        );
      case ViewCommandIncomplete(
        kind: ViewActionKind.invoke || ViewActionKind.open,
      ):
        throw StudioException.said(
          ErrorKind.studio,
          'The view names no key or no action to run.',
          call: const .named('invoke'),
        );
      case ViewInvokeCommand(:final key, :final action, :final args):
        final rows = await invokeAll(deps.wyrm, key, action, args);
        for (final r in rows) {
          requireSuccess(r, key, action);
        }
        answer = rows;
        return state.copyWith.views(
          result: ViewResult.ran(
            key: key,
            action: action,
            answer: rows.isEmpty ? null : viewAnswerText(rows.first),
          ),
        );
      case ViewOpenCommand(:final page, :final params):
        await null;
        dispatchSync(OpenViewPageAction(page, params: params.unlock));
        return null;
      case ViewCommandUnknown():
        throw StudioException.said(
          ErrorKind.studio,
          'Studio runs no action named `$name`.',
        );
    }
  }
}
