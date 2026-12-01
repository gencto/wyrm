import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/change_op.dart';
import 'package:models/change_side.dart';
import 'package:models/plain_value.dart';
import 'package:models/staged_change.dart';
import 'package:wyrm_client/wyrm_client.dart' show Perm;

import '../../../wyrm/calls.dart';
import '../../../wyrm/decode/plain_value.dart';
import '../../../wyrm/mappers/value_text.dart';
import '../../app_state.dart';
import '../../changes/actions/add_changes_action.dart';
import '../../common/action.dart';

/// Stages [action] on [key] with [args]: an action at level `config`
/// changes how the network runs, so it waits for Review and apply with the
/// other edits (canvas *Explorer · Actions*: Configure · staged).
class StageInvokeAction extends Action {
  StageInvokeAction(
    this.key,
    this.action,
    this.args, {
    this.display,
    this.keepEmpty = const {},
  });

  final String key;
  final String action;
  final Map<String, Object?> args;
  final String? display;

  /// Arguments staged even when empty ([argsToSend], [clearedNames]).
  final Set<String> keepEmpty;

  @override
  AppState? reduce() {
    final sent = argsToSend(args, keepEmpty: keepEmpty);
    final shown = [
      for (final e in sent.entries) '${e.key}: ${_short(e.value)}',
    ].join(', ');
    final at = DateTime.now().microsecondsSinceEpoch;
    dispatchSync(
      AddChangesAction(
        [
          StagedChange(
            id: 'invoke:$key ▸ $action:$at',
            op: action.startsWith('remove')
                ? ChangeOp.remove
                : (action.startsWith('add') ? ChangeOp.add : ChangeOp.edit),
            key: key,
            field: display ?? action,
            to: ChangeSide.text(shown.isEmpty ? action : shown),
            level: Perm.config,
            action: action,
            args: sent.lock,
          ),
        ].lock,
      ),
    );
    return null;
  }

  static String _short(Object? v) {
    // A field cleared in an `edit`: sent as `null` (spec 05 0.2.38).
    if (v == clearedArg) {
      return 'null';
    }
    final s = switch (plainValueOf(v)) {
      PlainValueBytes(:final bytes) => '${bytes.length} bytes',
      // A name cleared (`display`, ADR 0042 §4).
      PlainValueText(text: '') => '""',
      final p => plainText(p),
    };
    return s.length > 40 ? '${s.substring(0, 39)}…' : s;
  }
}
