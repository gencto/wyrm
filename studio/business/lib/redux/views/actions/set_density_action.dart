import 'package:models/views_density.dart';

import '../../app_state.dart';
import '../../common/action.dart';

class SetDensityAction extends Action {
  SetDensityAction(this.density);

  final ViewsDensity density;

  @override
  AppState reduce() => state.copyWith.views(density: density);
}
