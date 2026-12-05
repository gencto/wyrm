import 'package:async_redux/async_redux.dart';
import 'package:models/view_origin.dart';

import '../../app_state.dart';
import '../../common/action.dart';

/// *Edit* of a kept project (docs/design/specs/views-builder.md): its
/// draft becomes what the views lab holds, with *Project* on, so the lab
/// opens on it and *Save to Studio* writes the draft back. Nothing happens
/// when the project is not kept.
class EditViewProjectAction extends Action with NonReentrant {
  EditViewProjectAction(this.id);

  final String id;

  @override
  Future<AppState?> reduce() async {
    final kept = await deps.viewProjects.read(id);
    if (kept == null) {
      return null;
    }
    return state.copyWith.views(
      sample: ViewOrigin.kept(id),
      manifest: kept.manifest,
      docs: views.docs.addMap(kept.docs),
      source: '',
      refine: '',
      project: true,
      editing: id,
      // a run of it in Studio ends here: its page closes nothing
      running: false,
      readOnly: false,
      stack: const .empty(),
      result: null,
    );
  }
}
