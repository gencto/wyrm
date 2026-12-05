import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/view_action_kind.dart';
import 'package:wyrm_client/wyrm_client.dart';

import '../mappers/values.dart';

/// One action of a view's surface, read from the event genui hands over
/// (docs/design/specs/genui-views.md §3.1): its name and its context, a
/// JSON object whose paths Studio has resolved. What `RunViewAction` runs.
sealed class ViewCommand {
  const ViewCommand();
}

/// `wyrm.set {key, value}`.
final class ViewSetCommand extends ViewCommand {
  const ViewSetCommand({
    required this.key,
    required this.value,
    required this.shown,
  });

  final String key;
  final Value value;

  /// The value as the context gives it, for the line that says what was
  /// written.
  final String shown;
}

/// `wyrm.invoke {key, action, args?}`.
final class ViewInvokeCommand extends ViewCommand {
  const ViewInvokeCommand({required this.key, required this.action, this.args});

  final String key;
  final String action;

  /// The arguments; null when the context has none (or an empty map).
  final Value? args;
}

/// `wyrm.open {page, params}`.
final class ViewOpenCommand extends ViewCommand {
  const ViewOpenCommand({required this.page, required this.params});

  /// Empty when the context names none.
  final String page;

  /// Parameter name → its value (a full key); the values that are no text
  /// are left out.
  final IMap<String, String> params;
}

/// An action Studio runs whose context lacks what it needs: a `set`
/// without its key or value, an `invoke` without its key or action.
final class ViewCommandIncomplete extends ViewCommand {
  const ViewCommandIncomplete(this.kind);

  final ViewActionKind kind;
}

/// An action Studio does not run.
final class ViewCommandUnknown extends ViewCommand {
  const ViewCommandUnknown(this.name);

  final String name;
}

/// The action [name] with its [context] typed.
ViewCommand viewCommandOf(String name, Map<String, Object?> context) {
  final kind = ViewActionKind.fromWire(name);
  switch (kind) {
    case null:
      return ViewCommandUnknown(name);
    case ViewActionKind.set:
      final key = context['key'];
      final value = context['value'];
      if (key is! String || key.isEmpty || value == null) {
        return const ViewCommandIncomplete(ViewActionKind.set);
      }
      return ViewSetCommand(
        key: key,
        value: Value.from(value),
        shown: '$value',
      );
    case ViewActionKind.invoke:
      final key = context['key'];
      final action = context['action'];
      if (key is! String || action is! String) {
        return const ViewCommandIncomplete(ViewActionKind.invoke);
      }
      final args = context['args'];
      return ViewInvokeCommand(
        key: key,
        action: action,
        args: args is Map && args.isNotEmpty ? Value.from(args) : null,
      );
    case ViewActionKind.open:
      final page = context['page'];
      final params = context['params'];
      return ViewOpenCommand(
        page: page is String ? page : '',
        params: {
          if (params is Map)
            for (final e in params.entries)
              if (e.value case final String v) '${e.key}': v,
        }.lock,
      );
  }
}

/// The first row an `invoke` answered, as the line that says what was run
/// writes it.
String viewAnswerText(Value row) => '${toDart(row)}';
