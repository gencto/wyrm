import '../../app_state.dart';
import '../../common/action.dart';

/// The point [key] in the inspector, the node on screen staying; null
/// shows the node itself (docs/design/specs/explorer.md §4 "nothing
/// selected"). An action picked of the point before goes with it; one of
/// the node stays. It reads nothing (`SelectPointAction` does).
class ShowPointAction extends Action {
  ShowPointAction(this.key);

  final String? key;

  @override
  AppState? reduce() => key == nodes.point
      ? null
      : state.copyWith.nodes(
          point: key,
          anchor: key ?? nodes.anchor,
          action: nodes.actionPoint == null ? nodes.action : null,
          actionPoint: null,
        );
}
