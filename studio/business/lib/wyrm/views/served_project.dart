import 'dart:convert';

import 'package:models/view_project_content.dart';
import 'package:wyrm_client/wyrm_client.dart' show platformNet;

import '../decode/preview_handoff.dart';

/// The path Studio's viewer server serves the published project [id] at
/// (`ViewerServer`, ADR 0057).
String servedProjectPath(String id) =>
    '/viewer/api/projects/${Uri.encodeComponent(id)}';

/// What the viewer server answers for a project: [projectWireOf] as JSON.
String servedProjectText(ViewProjectContent project) =>
    jsonEncode(projectWireOf(project));

/// The published project [id] from Studio's viewer server at [base], for
/// the session [bearer]; null when the server does not serve it to this
/// session (it names no reason) or the answer does not read.
Future<ViewProjectContent?> fetchServedProject(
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
    if (reply.status != 200) {
      return null;
    }
    return viewProjectContentOf(
      jsonDecode(utf8.decode(reply.body)),
    ).orWarn('served project');
  } on FormatException {
    return null;
  } finally {
    net.close();
  }
}
