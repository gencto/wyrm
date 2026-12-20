import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/live_value.dart';

import '../../../wyrm/decode/flow_rows.dart';
import '../../app_state.dart';
import '../../common/action.dart';

/// Live values of the deployed flow's ports and parameters from its watch
/// (ADR 0038 §3); [reset] drops the ones held before, [gone] the ones of
/// those nodes (a `repeat`'s instances that stopped, spec 06 0.2.44)
/// before [changed] comes.
class SetFlowPortsAction extends Action {
  SetFlowPortsAction(this.changed, {this.reset = false, this.gone = const {}});

  final Map<String, LiveValue> changed;
  final bool reset;
  final Set<String> gone;

  @override
  AppState? reduce() {
    final ports = flowEditor.ports;
    final drops =
        ports.isNotEmpty &&
        (reset || (gone.isNotEmpty && ports.keys.any(_isGone)));
    if (changed.isEmpty && !drops) {
      return null;
    }
    final base = reset
        ? ports.clear()
        : (gone.isEmpty ? ports : ports.removeWhere((k, _) => _isGone(k)));
    return state.copyWith.flowEditor(ports: base.addAll(changed.lock));
  }

  bool _isGone(String key) => isKeyOfAny(key, gone);
}
