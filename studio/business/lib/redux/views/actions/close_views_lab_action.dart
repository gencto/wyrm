import 'package:models/view_origin.dart';
import 'package:models/view_sample.dart';

import '../../app_state.dart';
import '../../common/action.dart';

/// The lab is left: every subscription and list of the view is closed and
/// its values are dropped.
class CloseViewsLabAction extends Action {
  @override
  AppState? reduce() {
    deps.viewBridge.close();
    return state.copyWith.views(
      open: false,
      // A kept project that was being edited is let go: the lab opens on
      // its samples the next time.
      sample: views.sample is ViewOriginKept
          ? const ViewOrigin.sample(ViewSample.demoPlant)
          : views.sample,
      manifest: null,
      project: views.sample is! ViewOriginKept && views.project,
      data: const .empty(),
      keys: const .empty(),
      children: const .empty(),
    );
  }
}
