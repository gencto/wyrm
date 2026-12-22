import '../../app_state.dart';
import '../../common/action.dart';

/// The action picked on the Actions tab (null: none), its form in the
/// inspector: the selected node's own, or ([onPoint]) one of the point in
/// the inspector.
class SetActionAction extends Action {
  SetActionAction(this.action, {this.onPoint = false});

  final String? action;
  final bool onPoint;

  @override
  AppState reduce() => state.copyWith.nodes(
    action: action,
    actionPoint: onPoint && action != null ? nodes.point : null,
  );
}
