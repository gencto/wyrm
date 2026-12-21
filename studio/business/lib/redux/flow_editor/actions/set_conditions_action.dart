import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/field_id.dart';

import '../../../wyrm/mappers/block_cfg.dart';
import '../../../wyrm/mappers/flow_mapper.dart';
import '../../../wyrm/mappers/table_blocks.dart';
import '../../app_state.dart';
import '../../common/action.dart';
import 'set_param_ports_action.dart';

/// The list of conditions of the field [field] of block [block] as the
/// builder hands it on ([items]; flow-editor.md §29), or typed whole as
/// JSON ([SetConditionsAction.typed], the value viewer). Each value is
/// typed by its operator, and one that was not edited stays as the config
/// held it. The conditions are numbered again as the engine numbers them
/// (through the groups), and the wire into `value.<n>` and that port's pin
/// go with their condition to its new number, or leave with it. A list the
/// engine would refuse for its size (ADR 0077 §3) is not written. A field
/// that is no list of conditions changes nothing.
class SetConditionsAction extends Action {
  SetConditionsAction(this.block, this.field, IList<CondItemEdit> this.items)
    : typed = null,
      whole = false;

  SetConditionsAction.typed(
    this.block,
    this.field,
    JsonValue this.typed, {
    this.whole = true,
  }) : items = null;

  final String block;
  final FieldId field;
  final IList<CondItemEdit>? items;
  final JsonValue? typed;

  /// The list is complete (saved), not typed key by key.
  final bool whole;

  @override
  AppState? reduce() {
    final base = flowEditor.base;
    final b = base.draft?.blocks[block];
    final p = base.fields[block]?.where((x) => x.id == field).firstOrNull?.spec;
    final t = b == null ? null : base.types[b.type];
    if (b == null || p == null || t == null || !isConditions(p)) {
      return null;
    }
    final stored = b.param(p.name);
    final write = switch ((items, typed)) {
      (final edits?, _) => conditionsOfEdits(
        edits,
        stored,
        p.items.where((i) => i.key == condOpKey).firstOrNull,
      ),
      (_, final json?) => conditionsTyped(json, stored),
      _ => null,
    };
    if (write == null || condRefusalOf(write.value) != null) {
      return null;
    }
    if (!whole) {
      deps.flowPreview.typing();
    }
    final prefix = dynFamiliesOf(
      t,
    ).where((f) => f.index && f.param == p.name).firstOrNull?.prefix;
    dispatchSync(
      SetParamPortsAction(
        b.id,
        p.name,
        write.value,
        (port) =>
            prefix == null ? port : movedIndexPort(port, prefix, write.moved),
      ),
    );
    return null;
  }
}
