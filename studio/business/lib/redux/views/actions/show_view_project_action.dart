import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/grant.dart';
import 'package:models/view_origin.dart';
import 'package:models/view_project_content.dart';

import '../../../wyrm/decode/view_schema.dart';
import '../../../wyrm/mcp/studio_host.dart' show StillWanted;
import '../../app_state.dart';
import '../../common/action.dart';
import 'site_writes.dart';
import 'sync_view_action.dart';

/// Shows a kept project in a preview window (docs/studio.md §7.9): its
/// documents replace the lab's samples, the project's manifest is the one
/// read, and the bridge follows its home page. [catalog] is the catalog's
/// schemas, as the catalog in `ui` writes them; the viewer's grants decide
/// which pages the menu shows.
class ShowViewProjectAction extends Action with SyncsView, ReadsSiteWrites {
  ShowViewProjectAction(
    this.project, {
    required this.catalog,
    this.writes = false,
    this.inStudio = false,
    this.servedInBrowser = false,
    this.still,
  });

  final ViewProjectContent project;
  final Map<String, Object> catalog;

  /// The project may set values and run actions; off: it only shows.
  final bool writes;

  /// It runs inside Studio (*Open* in Views), not in a preview window.
  final bool inStudio;

  /// The server that sent it says its HTML pages may be drawn in a browser.
  /// Of a project Studio keeps, its own switch decides.
  final bool servedInBrowser;

  /// Whether it is still wanted, asked right before it shows; null: it is.
  final StillWanted? still;

  @override
  Future<AppState?> reduce() async {
    final me = await deps.session?.identity();
    final site = await siteWritesFor(project.docs);
    if (!(still?.call() ?? true)) {
      return null;
    }
    // The project's frame shows the time from the first frame on.
    final shown = state
        .copyWith(clock: state.clock.copyWith(now: deps.clock()))
        .copyWith
        .views(
          sample: ViewOrigin.kept(project.id),
          manifest: project.manifest,
          docs: project.docs,
          source: '',
          refine: '',
          catalog: viewCatalogOf(catalog),
          grants: [
            if (me != null)
              for (final g in me.grants) Grant(key: g.k, level: g.p),
          ].lock,
          project: true,
          readOnly: !writes,
          artifactWrites: site,
          servedInBrowser: servedInBrowser,
          running: inStudio,
          editing: null,
          open: true,
          stack: const .empty(),
          result: null,
        );
    return synced(shown, reset: true);
  }
}
