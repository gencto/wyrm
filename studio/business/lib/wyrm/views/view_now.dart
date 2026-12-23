import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/view_artifact.dart';
import 'package:models/view_check.dart';
import 'package:models/view_check_level.dart';
import 'package:models/view_origin.dart';
import 'package:models/view_place.dart';
import 'package:models/view_sample.dart';

import '../../common/memo.dart';
import '../../redux/views/models/views_state.dart';
import '../decode/artifact_decl.dart';
import '../decode/view_doc.dart';
import '../decode/view_project.dart';
import 'view_project.dart';

/// The files of a sample of the lab (files of `app/assets/views/`) and the
/// name it goes by.
extension ViewSampleFiles on ViewSample {
  /// The name the lab shows, and a project's id when it has none.
  String get title => switch (this) {
    ViewSample.demoPlant => 'demo-plant',
    ViewSample.pumpStation => 'pump-station',
  };

  /// The A2UI document.
  String get doc => switch (this) {
    ViewSample.demoPlant => 'demo-plant.a2ui.jsonl',
    ViewSample.pumpStation => 'pump-station.a2ui.jsonl',
  };

  /// The refine turn, if it has one.
  String? get refine => switch (this) {
    ViewSample.demoPlant => null,
    ViewSample.pumpStation => 'pump-station.refine.a2ui.jsonl',
  };

  /// The project manifest, if it has one.
  String? get project => switch (this) {
    ViewSample.demoPlant => 'demo-plant.project.json',
    ViewSample.pumpStation => null,
  };
}

/// The names of the lab's samples, in their order.
final IList<String> viewSampleTitles = [
  for (final s in ViewSample.values) s.title,
].lock;

/// The sample named [title] ([ViewSampleFiles.title]); null for none.
ViewSample? viewSampleTitled(String title) =>
    ViewSample.values.where((s) => s.title == title).firstOrNull;

/// What [ViewOrigin] the lab shows, as the lab names it.
extension ViewOriginTitle on ViewOrigin {
  /// The sample's name, `pasted`, or the kept project's id.
  String get title => switch (this) {
    ViewOriginSample(:final sample) => sample.title,
    ViewOriginPasted() => 'pasted',
    ViewOriginKept(:final id) => id,
  };

  /// The sample shown; null for pasted text and a kept project.
  ViewSample? get sample => switch (this) {
    ViewOriginSample(:final sample) => sample,
    ViewOriginPasted() || ViewOriginKept() => null,
  };
}

/// Every file the lab reads.
List<String> get viewSampleFiles => [
  for (final s in ViewSample.values) ...[s.doc, ?s.refine, ?s.project],
  'demo-device.a2ui.jsonl',
];

/// What the lab shows now: the document on screen, and the project and
/// page around it when the *Project* switch is on.
final class ViewNow {
  const ViewNow({
    required this.doc,
    required this.bindings,
    this.project,
    this.page,
    this.place,
    this.artifact,
    this.fault,
  });

  final ViewDoc doc;
  final ViewBindings bindings;
  final ViewProject? project;
  final ViewPageDef? page;
  final ViewPlace? place;

  /// The HTML file the page is (ADR 0058); null: an A2UI page.
  final ViewArtifact? artifact;

  /// Why the project is not shown (a manifest that does not read).
  final String? fault;

  /// What is written at the root of the data model: `$name` and `$key` of
  /// the page's first parameter.
  Map<String, String> get root => switch (place?.params.values.firstOrNull) {
    final key? => {r'$name': key.split('/').last, r'$key': key},
    null => const {},
  };
}

/// The document of a page that is an HTML file: it has none.
final ViewDoc _html = parseViewDoc('');

final _last = Memo<ViewNow>();

/// [v] as a [ViewNow]. The answer for the same texts and place is kept, so
/// a connector that asks on every store change parses nothing.
ViewNow viewNow(ViewsState v) => _last.of([
  v.docs,
  v.source,
  v.refine,
  v.project,
  v.sample,
  v.manifest,
  v.stack,
], () => _viewNow(v));

ViewNow _viewNow(ViewsState v) {
  ViewNow plain([String? fault]) {
    final doc = parseViewDoc(v.source, refine: v.refine);
    return ViewNow(doc: doc, bindings: bindingsOf(doc), fault: fault);
  }

  final manifest = v.docs[v.manifest ?? v.sample.sample?.project ?? ''];
  if (!v.project || manifest == null) {
    return plain();
  }
  final ViewProject project;
  try {
    project = viewProjectOf(manifest);
  } on FormatException catch (e) {
    return plain(e.message);
  }
  final place = v.stack.lastOrNull ?? ViewPlace(page: project.home);
  final page = project.page(place.page);
  if (page == null) {
    return plain('The project has no page `${place.page}`.');
  }
  final params = page.safeParams(place.params.unlockView);
  if (page.artifact case final a?) {
    return ViewNow(
      doc: _html,
      bindings: const ViewBindings(),
      project: project,
      page: page,
      place: place,
      artifact: filledArtifact(a, params),
    );
  }
  final doc = parseViewDoc(
    v.docs[page.doc] ?? '',
    params: params,
  );
  return ViewNow(
    doc: doc,
    bindings: bindingsOf(doc),
    project: project,
    page: page,
    place: place,
  );
}

/// The keys the page [id] of [project] reads with the parameters [given]
/// (for its badge
/// and for whether it is in a viewer's menu).
Set<String> pageKeys(
  ViewProject project,
  String id,
  Map<String, String> docs, [
  Map<String, String> given = const {},
]) {
  final page = project.page(id);
  if (page == null) {
    return const {};
  }
  final params = page.safeParams(given);
  if (page.artifact case final a?) {
    return filledArtifact(a, params).reads.toSet();
  }
  final doc = parseViewDoc(docs[page.doc] ?? '', params: params);
  return {
    ...bindingsOf(doc).read,
    for (final a in artifactsOf(doc).values) ...a.reads,
  };
}

final _checks = Memo<IList<ViewCheck>>();

/// The lines of the lab's Checks tab: why the project is not shown, if it
/// is not, then the checks of the document on screen.
IList<ViewCheck> shownChecksOf(ViewsState v) {
  final now = viewNow(v);
  return _checks.of(
    [now, v.checks],
    () => [
      if (now.fault case final f?)
        ViewCheck(level: ViewCheckLevel.bad, text: f),
      ...v.checks,
    ].lock,
  );
}
