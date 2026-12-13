// The published project as Studio's viewer server sends it and the viewer
// reads it (ADR 0057).
import 'dart:convert';

import 'package:business/wyrm/decode/preview_handoff.dart';
import 'package:business/wyrm/views/new_view_project.dart';
import 'package:business/wyrm/views/served_project.dart';
import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:models/view_project_content.dart';

void main() {
  test('what the server writes for a project, the viewer reads back', () {
    final docs = emptyViewProject(id: 'boiler', title: 'Boiler house');
    final project = ViewProjectContent(
      id: 'boiler',
      title: 'Boiler house',
      manifest: docs.keys.first,
      docs: docs.lock,
    );
    final read = viewProjectContentOf(
      jsonDecode(servedProjectText(project)),
    ).orWarn('test');
    expect(read, project);
  });

  test('a project id is one segment of the path', () {
    expect(servedProjectPath('boiler'), '/viewer/api/projects/boiler');
    expect(servedProjectPath('a/b'), '/viewer/api/projects/a%2Fb');
  });
}
