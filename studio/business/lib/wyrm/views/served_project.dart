import 'dart:convert';

import 'package:models/view_project_content.dart';
import 'package:wyrm_client/wyrm_client.dart' show platformNet;

import '../artifacts/artifact_rules.dart';
import '../decode/preview_handoff.dart';

/// The path Studio's viewer server serves the published project [id] at
/// (`ViewerServer`, ADR 0057).
String servedProjectPath(String id) =>
    '/viewer/api/projects/${Uri.encodeComponent(id)}';

/// What the viewer server answers for a project: [projectWireOf] as JSON,
/// with whether the project may set values and run actions, and whether its
/// HTML pages (ADR 0058) are drawn in a browser: when they are not, their
/// files are not sent.
String servedProjectText(
  ViewProjectContent project, {
  required bool writes,
  required bool artifacts,
}) => jsonEncode({
  ...projectWireOf(
    artifacts
        ? project
        : project.copyWith(
            docs: project.docs.removeWhere((file, _) => isArtifactFile(file)),
          ),
  ),
  'writes': writes,
  'artifacts': artifacts,
});

/// A published project as the viewer got it.
final class ServedView {
  const ServedView({
    required this.project,
    required this.writes,
    this.artifacts = false,
  });

  final ViewProjectContent project;

  /// The project may set values and run actions; off: it only shows.
  final bool writes;

  /// Its HTML pages are drawn in a browser.
  final bool artifacts;
}

/// The published project [id] from Studio's viewer server at [base], for
/// the session [bearer]; null when the server does not serve it to this
/// session (it names no reason) or the answer does not read.
Future<ServedView?> fetchServedProject(
  Uri base,
  String id, {
  required String bearer,
}) async {
  final net = platformNet(null);
  try {
    final reply = await net.send(
      'GET',
      base.resolve(servedProjectPath(id)),
      bearer: bearer,
    );
    return reply.status == 200 ? servedViewOf(utf8.decode(reply.body)) : null;
  } on FormatException {
    return null;
  } finally {
    net.close();
  }
}

/// [text] of [servedProjectText] as a [ServedView]; null when it does not
/// read.
ServedView? servedViewOf(String text) {
  final Object? wire;
  try {
    wire = jsonDecode(text);
  } on FormatException {
    return null;
  }
  final project = viewProjectContentOf(wire).orWarn('served project');
  if (project == null || wire is! Map<String, Object?>) {
    return null;
  }
  return ServedView(
    project: project,
    writes: wire['writes'] == true,
    artifacts: wire['artifacts'] == true,
  );
}
