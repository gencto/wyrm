import 'package:models/field_id.dart';
import 'package:models/hint_editor.dart';

import '../../../wyrm/mappers/block_cfg.dart';
import '../../../wyrm/mappers/flow_blocks.dart';
import '../../../wyrm/mappers/flow_canvas.dart';
import '../../../wyrm/mappers/flow_fields.dart';
import '../../../wyrm/mappers/table_blocks.dart';
import '../../app_state.dart';
import '../../common/action.dart';
import 'set_block_param_action.dart';
import 'set_operand_value_action.dart';

/// [text] typed into the field [field] of block [block]: what an inspector
/// row and the value viewer's Save both do (spec §15). The field's kind
/// reads the text (a number, a bool, JSON; `fieldEditOf`, `typedText`); a
/// parameter goes into the config, an operand into `values`, an argument
/// into `args`, a custom block's input into its `defaults`. A field that is
/// not typed (bound, an output) changes nothing. A block's form is picked,
/// not typed (`SetBlockFormAction` with its id).
///
/// A text or a number comes key by key, so the draft's preview waits for
/// the typing to pause (`FlowPreviewService.typing`); a toggle, a choice
/// and a [whole] text (the viewer's Save) are one step and run soon.
class TypeFieldAction extends Action {
  TypeFieldAction(this.block, this.field, this.text, {this.whole = false});

  final String block;
  final FieldId field;
  final String text;

  /// The text is complete (saved, not typed key by key).
  final bool whole;

  @override
  AppState? reduce() {
    final base = flowEditor.base;
    final d = base.draft;
    final b = d?.blocks[block];
    if (d == null || b == null) {
      return null;
    }
    final f = base.fields[block]?.where((x) => x.id == field).firstOrNull;
    final edit = f == null ? null : fieldEditOf(b, f, d.edges).edit;
    if (f == null || edit == null) {
      return null;
    }
    if (!whole && edit != FieldEdit.toggle && edit != FieldEdit.choice) {
      deps.flowPreview.typing();
    }
    final value = typedText(text, edit);
    final empty = text.trim().isEmpty;
    if (b.id == blockInputsId) {
      // The default of a custom block's input.
      final defaults = empty
          ? b.cfgDefaults.remove(f.name)
          : b.cfgDefaults.add(f.name, value);
      dispatchSync(
        SetBlockParamAction(
          b.id,
          BlockCfgKey.defaults.wire,
          JsonMap.fields(defaults),
        ),
      );
    } else if (f.operand) {
      dispatchSync(SetOperandValueAction(b.id, f.inPort!, value));
    } else if (f.kind == FieldKind.arg) {
      // Nothing typed: an argument the action may go without leaves the
      // call; any other is sent as nothing.
      final args = empty && f.argSpec != null && !f.argSpec!.required
          ? b.cfgArgs.remove(f.name)
          : b.cfgArgs.add(f.name, empty ? const JsonNull() : value);
      // An empty map stays a map: the block still names its arguments.
      dispatchSync(
        SetBlockParamAction(b.id, BlockCfgKey.args.wire, JsonMap.fields(args)),
      );
    } else if (f.spec case final p?) {
      // A repeat's `columns` and `values` come as rows of an input and
      // what binds it: the engine reads them as a map.
      // A map of cells comes as rows too; a list of conditions with every
      // value a text, typed here by its operator.
      final v = isRepeatBinding(b.type, p.key)
          ? repeatBindingOf(value, p.key!)
          : isCellMap(p)
          ? cellsOfRows(value)
          : isConditions(p)
          ? conditionsOfRows(value, p.items)
          : p.hint?.editor == HintEditor.columns
          ? columnsValueOf(p, columnNamesOf(value))
          : value;
      // The engine refuses more conditions, or a longer list, at deploy
      // (ADR 0077 §3): they are not written.
      if (isConditions(p) && condRefusalOf(v) != null) {
        return null;
      }
      dispatchSync(SetBlockParamAction(b.id, p.name, v));
    }
    return null;
  }
}
