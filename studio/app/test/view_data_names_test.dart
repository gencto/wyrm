import 'package:business/redux/services/view_bridge/view_bridge.dart';
import 'package:business/wyrm/decode/view_doc.dart' as doc;
import 'package:business/wyrm/decode/view_schema.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:ui/views/catalog/bind.dart';
import 'package:ui/views/catalog/wyrm_catalog.dart';

// The view bridge (business) writes a surface's data model and the catalog
// (ui) reads it back; neither package sees the other, so the names they
// share are pinned here.
void main() {
  test('the catalog reads the roots and the marks the bridge writes', () {
    expect(metaRoot, viewMetaRoot);
    expect(qualityRoot, viewQualityRoot);
    expect(childrenSegment, doc.childrenSegment);
    for (final mark in ViewQualityMark.values) {
      expect(
        ViewQuality.values.map((q) => q.wire),
        contains(mark.wire),
        reason: mark.name,
      );
    }
  });

  test('every part of the catalog reaches the checks as a schema', () {
    final catalog = viewCatalogOf(wyrmCatalogSchemas());

    expect(catalog.keys.toSet(), wyrmPartSchemas.keys.toSet());
    for (final schema in catalog.values) {
      expect(schema.fields.keys, contains('properties'));
    }
  });
}
