import '../../../wyrm/flow_each.dart';
import '../../../wyrm/mappers/block_cfg.dart';
import '../../../wyrm/mappers/flow_blocks.dart';
import '../../app_state.dart';
import '../../common/action.dart';
import 'enter_block_action.dart';

/// `Open inside` of the instance [block] of a custom block (spec §20): the
/// canvas shows the block's inside, running under that instance. Of a
/// `repeat`: the block it runs, as its row 0 runs it (spec 06 0.2.44);
/// the row bar goes to the others. Of an instance made once per item
/// (`each`, spec 06 0.2.47): its block as the copy shown runs it.
class OpenInstanceAction extends Action {
  OpenInstanceAction(this.block);

  final String block;

  @override
  AppState? reduce() {
    final d = flowEditor.draft;
    final b = d?.blocks[block];
    if (blockNameOf(b?.type) case final name?) {
      // An instance made once per item opens as the copy it shows runs it
      // (spec §31); one with an empty list has no copy: no node runs.
      dispatchSync(
        EnterBlockAction(
          name,
          instance: block,
          row: shownCopyOf(b, flowEditor.shownCopies),
        ),
      );
    } else if (d != null && b != null && opensRow(d, b)) {
      if (b.cfgText(BlockCfgKey.block) case final name?) {
        dispatchSync(EnterBlockAction(name, instance: block, row: 0));
      }
    }
    return null;
  }
}
