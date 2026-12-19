import 'package:models/view_projects_filter.dart';

import '../../app_state.dart';
import '../../common/action.dart';

/// Which projects the Views workspace lists.
class SetViewProjectsFilterAction extends Action {
  SetViewProjectsFilterAction(this.filter);

  final ViewProjectsFilter filter;

  @override
  AppState? reduce() => filter == views.projectsFilter
      ? null
      : state.copyWith.views(projectsFilter: filter);
}
