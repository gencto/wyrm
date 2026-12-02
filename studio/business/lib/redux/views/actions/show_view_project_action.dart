import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/view_project_content.dart';
import 'package:wyrm_client/wyrm_client.dart' show Grant;

import '../../app_state.dart';
import '../../common/action.dart';
import 'sync_view_action.dart';

/// Shows a kept project in a preview window (docs/studio.md §7.9): its
/// documents replace the lab's samples, the project's manifest is the one
/// read, and the bridge follows its home page. [catalog] is the catalog's
/// schemas, as the lab keeps them; the viewer's grants decide which pages
/// the menu shows.
class ShowViewProjectAction extends Action with SyncsView {
  ShowViewProjectAction(this.project, {required this.catalog});

  final ViewProjectContent project;
  final Map<String, Object> catalog;

  @override
  Future<AppState?> reduce() async {
    final me = await deps.session?.identity();
    syncView = resetView = true;
    return state.copyWith.views(
      sample: project.id,
      manifest: project.manifest,
      docs: project.docs,
      source: '',
      refine: '',
      catalog: catalog.lock,
      grants: [
        for (final g in me?.grants ?? const <Grant>[]) (g.k, g.p.wire),
      ].lock,
      project: true,
      open: true,
      stack: const .empty(),
      result: null,
    );
  }
}
