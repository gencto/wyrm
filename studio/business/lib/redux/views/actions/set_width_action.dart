import 'package:models/views_width.dart';

import '../../app_state.dart';
import '../../common/action.dart';

class SetWidthAction extends Action {
  SetWidthAction(this.width);

  final ViewsWidth width;

  @override
  AppState reduce() => state.copyWith.views(width: width);
}
