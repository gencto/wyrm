import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/json_value.dart';

import '../../redux/view_editor/models/view_editor_state.dart';
import '../decode/artifact_decl.dart';
import '../decode/view_doc.dart';
import '../decode/view_draft.dart';
import '../decode/view_project.dart';
import '../views/view_editor.dart';
import 'artifact_page.dart';
import 'artifact_rules.dart';

// An HTML file taken into a project's draft (ADR 0058, *Import page*).

/// Why an HTML file is not taken into a project.
enum ArtifactImportFault { empty, tooLarge, forbidden, projectFull }

/// Why the HTML file [html] is not taken into the draft [e]; null when it
/// is.
ArtifactImportFault? importFaultOf(ViewEditorState e, String html) {
  switch (artifactFileFault(html)) {
    case .empty:
      return .empty;
    case .tooLarge:
      return .tooLarge;
    case .webRtc || .frame:
      return .forbidden;
    case null:
      break;
  }
  final size = e.docs.values.fold(html.length, (n, d) => n + d.length);
  return size > ArtifactLimits.projectBytes ? .projectFull : null;
}

/// The name a file [name] of a disk gets in a project: `plan.html`.
String artifactFileName(String name) {
  final stem = name
      .split(RegExp(r'[/\\]'))
      .last
      .replaceFirst(RegExp(r'\.html?$', caseSensitive: false), '');
  final words = RegExp('[a-z0-9]+')
      .allMatches(stem.toLowerCase())
      .map((m) => m.group(0)!)
      .join('-');
  return '${words.isEmpty
      ? 'page'
      : words.length > _stemLength
      ? words.substring(0, _stemLength)
      : words}.html';
}

/// Room for `-<n>` within the 59 characters a file's name may have.
const _stemLength = 54;

/// The draft [e] with [html] as a page. The same name again replaces the
/// page that shows it, declared anew: it is other code, so nobody has
/// allowed it to set values. A file a part shows is left alone, and the
/// new one gets a free name. Null when it is not taken in.
ViewEdited? importedPage(ViewEditorState e, String name, String html) {
  final manifest = e.manifest;
  final text = e.docs[manifest ?? ''];
  if (manifest == null || text == null || importFaultOf(e, html) != null) {
    return null;
  }
  final pages = editorPagesOf(e.docs, manifest);
  final claim = artifactClaimOf(html);
  final wanted = artifactFileName(name);
  // A name something still refers to is taken, its file there or not.
  final inParts = {
    for (final p in pages)
      if (p.artifact == null)
        ...artifactFilesOf(parseViewDoc(e.docs[p.doc] ?? '')),
  };
  final taken = {
    ...inParts,
    for (final p in pages) ?p.artifact?.file,
    ...e.docs.keys,
  };
  final old = pages.where((p) => p.artifact?.file == wanted).toList();
  if (old.length == 1 && !inParts.contains(wanted)) {
    final id = old.single.id;
    final next = manifestWithArtifact(text, id, claim.placed(wanted));
    return next == null
        ? null
        : ViewEdited(e.docs.add(manifest, next).add(wanted, html), page: id);
  }
  final stem = wanted.substring(0, wanted.length - '.html'.length);
  final file = _free(stem, (s) => taken.contains('$s.html'));
  final id = _free(stem, (s) => pages.any((p) => p.id == s));
  final next = manifestWithPage(
    text,
    id: id,
    title: claim.title ?? stem,
    doc: '$file.html',
    artifact: claim.placed('$file.html'),
  );
  return next == null
      ? null
      : ViewEdited(
          e.docs.add(manifest, next).add('$file.html', html),
          page: id,
        );
}

String _free(String stem, bool Function(String) taken) {
  var out = stem;
  for (var n = 2; taken(out); n++) {
    out = '$stem-$n';
  }
  return out;
}

/// [d] after the property [name] of its part [id] was set: a part
/// `Artifact` that names another file declares what that file asks for, and
/// sets nothing until a person allows it.
ViewPageDraft claimedPart(
  IMap<String, String> docs,
  ViewPageDraft d,
  String id,
  String name,
) {
  final part = d.parts[id];
  if (part == null || name != 'file' || partTypeOf(part) != artifactPart) {
    return d;
  }
  final placed = viewArtifactOf(part.entries);
  final claim = artifactClaimOf(docs[placed?.file ?? ''] ?? '');
  JsonValue? texts(IList<String> all) =>
      all.isEmpty ? null : JsonValue.of(all.unlock);
  var out = setProp(d, id, 'reads', texts(claim.reads));
  out = setProp(out, id, 'writes', texts(claim.writes));
  out = setProp(out, id, 'queries', texts(claim.queries));
  return setProp(out, id, 'allowWrites', null);
}
