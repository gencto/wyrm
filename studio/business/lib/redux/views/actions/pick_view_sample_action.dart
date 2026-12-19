import 'package:models/view_origin.dart';
import 'package:models/view_sample.dart';

import '../../../wyrm/views/view_now.dart';
import '../../app_state.dart';
import '../../common/action.dart';
import 'sync_view_action.dart';

/// Shows [sample] from its first message: no refine turn, the project's
/// home page. Nothing happens for none (a tab that names no sample).
class PickViewSampleAction extends Action with SyncsView {
  PickViewSampleAction(this.sample);

  final ViewSample? sample;

  @override
  AppState? reduce() {
    final sample = this.sample;
    if (sample == null) {
      return null;
    }
    return synced(pickedSample(state, sample), reset: true);
  }
}

/// [s] with [sample] on screen from its first message: no refine turn,
/// the project's home page.
AppState pickedSample(AppState s, ViewSample sample) => s.copyWith.views(
  sample: ViewOrigin.sample(sample),
  source: s.views.docs[sample.doc] ?? '',
  refine: '',
  project: s.views.project && sample.project != null,
  stack: const .empty(),
  result: null,
);
