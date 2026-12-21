import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/field_id.dart';
import 'package:models/hint_editor.dart';

import '../../../wyrm/mappers/table_blocks.dart';
import '../../app_state.dart';
import '../../common/action.dart';
import 'set_block_param_action.dart';

/// The columns [names] picked, in their order, for the field [field] of
/// block [block]: a parameter the catalog asks to edit as several columns
/// (`editor: columns`; flow-editor.md §30). They are stored as the list of
/// names the engine reads, so a name with a comma or a space stays one
/// name; none removes the parameter. Any other field changes nothing.
class PickColumnsAction extends Action {
  PickColumnsAction(this.block, this.field, this.names);

  final String block;
  final FieldId field;
  final IList<String> names;

  @override
  AppState? reduce() {
    final base = flowEditor.base;
    final b = base.draft?.blocks[block];
    final p = base.fields[block]
        ?.where((x) => x.id == field)
        .firstOrNull
        ?.spec;
    if (b == null || p == null || p.hint?.editor != HintEditor.columns) {
      return null;
    }
    dispatchSync(SetBlockParamAction(b.id, p.name, columnsValueOf(names)));
    return null;
  }
}
