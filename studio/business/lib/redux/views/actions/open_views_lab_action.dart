import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:flutter/services.dart';
import 'package:models/grant.dart';
import 'package:models/view_origin.dart';
import 'package:models/view_sample.dart';

import '../../../wyrm/decode/view_schema.dart';
import '../../../wyrm/views/view_now.dart';
import '../../app_state.dart';
import '../../common/action.dart';
import 'pick_view_sample_action.dart';
import 'site_writes.dart';
import 'sync_view_action.dart';

/// Opens the views lab: reads the sample documents (assets of `app`),
/// keeps [catalog] (part name → the JSON schema of its properties, from
/// the catalog in `ui`) and the viewer's grants for the checks, and shows
/// the sample chosen last, in one state.
class OpenViewsLabAction extends Action
    with WaitingAction, SyncsView, ReadsSiteWrites {
  OpenViewsLabAction({required this.catalog, this.bundle});

  final Map<String, Object> catalog;

  /// Where the samples are read from; the app's bundle when null.
  final AssetBundle? bundle;

  @override
  Future<AppState?> reduce() async {
    final from = bundle ?? rootBundle;
    final docs = <String, String>{};
    for (final f in viewSampleFiles) {
      docs[f] = await from.loadString('assets/views/$f');
    }
    final me = await deps.session?.identity();
    final grants = [
      if (me != null)
        for (final g in me.grants) Grant(key: g.k, level: g.p),
    ];
    // *Edit* handed a kept project over; else the lab shows its samples.
    final edited =
        state.views.editing != null && views.sample is ViewOriginKept;
    final site = edited ? await siteWritesFor(views.docs) : null;
    // The project's frame shows the time from the first frame on.
    final opened = state
        .copyWith(clock: state.clock.copyWith(now: deps.clock()))
        .copyWith
        .views(
          // a kept project handed over by *Edit* keeps its own documents
          docs: edited ? docs.lock.addAll(views.docs) : docs.lock,
          sample: edited
              ? views.sample
              : views.sample is ViewOriginKept
              ? const ViewOrigin.sample(ViewSample.demoPlant)
              : views.sample,
          manifest: edited ? views.manifest : null,
          project: edited || (views.sample is! ViewOriginKept && views.project),
          editing: null,
          running: false,
          readOnly: false,
          artifactWrites: site,
          servedInBrowser: false,
          catalog: viewCatalogOf(catalog),
          grants: grants.lock,
          open: true,
        );
    final sample = opened.views.sample.sample;
    return synced(
      sample == null ? opened : pickedSample(opened, sample),
      reset: true,
    );
  }
}
