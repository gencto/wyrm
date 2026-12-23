import 'package:business/wyrm/decode/mcp_args.dart';
import 'package:business/wyrm/mcp/document_reader.dart';
import 'package:business/wyrm/mcp/studio_tool.dart';
import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:models/json_value.dart';
import 'package:models/mcp_refusal.dart';
import 'package:models/view_project_content.dart';

/// A project with an HTML file of two parts for every name of [files].
ViewProjectContent _project(Iterable<String> files) => ViewProjectContent(
  id: 'p',
  title: 'P',
  manifest: 'project.json',
  docs: {
    'project.json': '{}',
    for (final f in files) f: 'x' * (DocumentReader.maxPart + 10),
  }.lock,
);

DocumentAsk _ask(String file, int from) => .of(
  McpArgs.of(
    JsonValue.of({'project': 'p', 'file': file, 'from': from}) as JsonMap,
    DocumentAsk.names,
  ),
);

void main() {
  final files = [for (var i = 0; i < 80; i++) 'f$i.html'];

  test('a reader that reads much does not end the reading of another', () {
    final reader = DocumentReader();
    final texts = _project(files);
    final first = reader.read(texts, _ask('f0.html', 0), reader: 'a');
    expect(first.base, isNull);
    for (final f in files) {
      reader.read(texts, _ask(f, 0), reader: 'b');
    }
    final last = reader.read(texts, _ask('f0.html', first.to), reader: 'a');
    expect(last.base, isNotNull);
  });

  test('the readings of a reader that is gone are dropped', () {
    final reader = DocumentReader();
    final texts = _project(files);
    final first = reader.read(texts, _ask('f0.html', 0), reader: 'a');
    reader.read(texts, _ask('f1.html', 0), reader: 'b', there: ['b']);
    expect(
      () => reader.read(texts, _ask('f0.html', first.to), reader: 'a'),
      throwsA(
        isA<ToolRefused>().having((r) => r.why, 'why', McpRefusal.stale),
      ),
    );
  });
}
