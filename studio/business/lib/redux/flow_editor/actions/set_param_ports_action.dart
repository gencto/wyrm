import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/field_id.dart';
import 'package:models/json_value.dart';
import 'package:models/undo_kind.dart';
import 'package:models/undo_tag.dart';

import '../../../wyrm/mappers/flow_canvas.dart';
import '../../app_state.dart';
import '../../common/action.dart';

/// Sets parameter [name] of block [id] to [value] (nothing removes it)
/// when the parameter makes ports of the block (`conditions` →
/// `value.<n>`, `cells` → `cell.<column>`): [moved] says where each port of
/// the block goes (itself, another name, or null when it left). The wires
/// into a port and out of its echo and the port's pin follow it, and leave
/// with it, in the same state as the parameter: one step of Undo.
class SetParamPortsAction extends Action {
  SetParamPortsAction(this.id, this.name, this.value, this.moved);

  final String id;
  final String name;
  final JsonValue value;
  final String? Function(String port) moved;

  @override
  AppState? reduce() {
    final d = flowEditor.draft;
    final b = d?.blocks[id];
    if (d == null || b == null) {
      return null;
    }
    final cfg = switch (value) {
      JsonNull() => b.cfg.remove(name),
      _ => b.cfg.add(name, value.raw),
    };
    var touched = false;
    String? to(String port) {
      final next = moved(port);
      touched = touched || next != port;
      return next;
    }

    final edges = [
      for (final e in d.edges)
        if (e.to == id)
          if (to(e.toPort) case final port?) e.copyWith(toPort: port) else null
        else if (e.from == id)
          if (to(e.fromPort) case final port?)
            e.copyWith(fromPort: port)
          else
            null
        else
          e,
    ].nonNulls.toIList();
    final pins = <String, bool>{};
    for (final MapEntry(:key, value: on) in b.pins.entries) {
      final field = FieldId.fromKey(key);
      if (field == null ||
          (field.kind != FieldKind.input && field.kind != FieldKind.output)) {
        pins[key] = on;
      } else if (to(field.name) case final port?) {
        pins[FieldId(field.kind, port).key] = on;
      }
    }
    // Typing in the field is one step of the history; a step that moved a
    // wire is its own.
    final tag = touched ? null : UndoTag(UndoKind.param, block: id, name: name);
    return state.copyWith.flowEditor(
      draft: d.copyWith(
        blocks: d.blocks.add(
          id,
          b.copyWith(cfg: cfg, pins: touched ? pins.lock : b.pins),
        ),
        edges: touched ? edges : d.edges,
      ),
      dirty: true,
      undo: undoPush(
        flowEditor.undo,
        d,
        tag: tag,
        lastTag: flowEditor.undoTag,
      ),
      redo: const IListConst([]),
      undoTag: tag,
    );
  }
}
