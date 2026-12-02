import 'package:models/views_tab.dart';

import '../../app_state.dart';
import '../../common/action.dart';

class SetTabAction extends Action {
  SetTabAction(this.tab);

  final ViewsTab tab;

  @override
  AppState reduce() => state.copyWith.views(tab: tab);
}
