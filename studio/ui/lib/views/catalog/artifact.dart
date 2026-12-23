import 'package:flutter/widgets.dart';
import 'package:genui/genui.dart';
import 'package:json_schema_builder/json_schema_builder.dart' as jsb;

import '../../artifacts/artifact_pane.dart';
import '../../artifacts/artifact_port.dart';
import '../../theme/sizes.dart';
import 'part_data.dart';
import 'schemas.dart';

final _texts = jsb.S.list(items: jsb.S.string());

/// `Artifact`: an HTML file of the project in a frame of its own (ADR 0058,
/// docs/design/specs/artifacts.md). `reads`, `writes` and `queries` say
/// what it may ask the host for; `allowWrites` is written by Studio, when a
/// person allows this file to set values.
final jsb.Schema artifactSchema = part(
  {
    'file': jsb.S.string(),
    'height': jsb.S.integer(minimum: 80, maximum: 4000),
    'reads': _texts,
    'writes': _texts,
    'queries': _texts,
    'allowWrites': jsb.S.string(),
  },
  ['file'],
);

final artifactItem = CatalogItem(
  name: 'Artifact',
  dataSchema: artifactSchema,
  widgetBuilder: (item) {
    final data = PartData.of(item);
    final pane = ArtifactPane(
      // A batch of values builds the parts again; the page stays.
      key: ValueKey('artifact-${item.id}'),
      vm: artifactOf(data),
    );
    final height = switch (data.datumAt('height')) {
      DatumNumber(:final value) => value.toDouble(),
      _ => AppSizes.viewArtifact,
    };
    // A box of a grid, a canvas or a stack gives the height itself.
    return LayoutBuilder(
      builder: (context, box) =>
          box.hasBoundedHeight ? pane : SizedBox(height: height, child: pane),
    );
  },
);

/// What the part declares.
ArtifactVm artifactOf(PartData data) {
  List<String> texts(String name) => [
    for (final d in data.datumsAt(name))
      if (d case DatumText(:final text)) text,
  ];
  return ArtifactVm(
    file: data.textAt('file') ?? '',
    reads: texts('reads'),
    writes: texts('writes'),
    queries: texts('queries'),
    allowWrites: data.textAt('allowWrites'),
  );
}
