// The published project as Studio's viewer server sends it and the viewer
// reads it (ADR 0057).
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
    final read = servedViewOf(
      servedProjectText(project, writes: true, artifacts: false),
    );
    expect(read?.project, project);
    expect(read?.writes, isTrue);
    expect(
      servedViewOf(servedProjectText(project, writes: false, artifacts: false))
          ?.writes,
      isFalse,
    );
    expect(servedViewOf('{"id": 1}'), isNull);
    expect(servedViewOf('not json'), isNull);
  });

  test('a project id is one segment of the path', () {
    expect(servedProjectPath('boiler'), '/viewer/api/projects/boiler');
    expect(servedProjectPath('a/b'), '/viewer/api/projects/a%2Fb');
  });
}
