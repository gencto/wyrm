import 'package:business/wyrm/decode/block_glyph.dart';
import 'package:business/wyrm/decode/decoded.dart';
import 'package:business/wyrm/decode/node_type.dart';
import 'package:business/wyrm/flow_view/palette_view.dart';
import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:models/block_category.dart';
import 'package:models/block_glyph.dart';
import 'package:models/block_type.dart';
import 'package:models/node_type.dart';
import 'package:wyrm_client/wyrm_client.dart';

import 'support/catalog_0246.dart';

/// The types of the catalog that are drawn with their section's sign on
/// purpose. Empty: every type has a sign of its own. A new type of the
/// engine is listed here only by a decision; else it gets its case in
/// [BlockGlyph], its drawing `block_<type>.svg` and its line in
/// `BlockGlyphIcon` (flow-editor.md §26).
const _sectionSign = <String>{};

void main() {
  final types = [
    for (final m in catalog0246())
      switch (nodeTypeOf(Value.from(m))) {
        Valid(:final value) => value,
        final Invalid<NodeType> i => fail('$i'),
      },
  ];

  test('every type of the engine catalog has a sign of its own', () {
    final none = [
      for (final t in types)
        if (BlockGlyph.ofType(t.type.wire) == null) t.type.wire,
    ];
    expect(none.toSet(), _sectionSign);
  });

  test('every section of the engine catalog is one the editor knows', () {
    expect(
      {
        for (final t in types)
          if (t.knownCategory == null) t.category,
      },
      isEmpty,
    );
  });

  test('a sign names a type of the catalog, once', () {
    final wires = [for (final g in BlockGlyph.values) ?g.wire];
    expect(wires.toSet().length, wires.length);
    expect(
      wires.toSet().difference({for (final t in types) t.type.wire}),
      isEmpty,
    );
  });

  test('a type with no sign falls back to its section, then to any block', () {
    final later = BlockType.fromWire('a_type_of_a_later_engine');
    expect(
      blockGlyphOf(later, category: BlockCategory.tables),
      BlockGlyph.groupTables,
    );
    expect(blockGlyphOf(later), BlockGlyph.generic);
    for (final c in BlockCategory.values) {
      expect(BlockGlyph.ofCategory(c).wire, isNull, reason: c.name);
    }
  });

  test('a custom block and its boundary blocks have one sign', () {
    expect(blockGlyphOf(const CustomType('mean2')), BlockGlyph.custom);
    expect(blockGlyphOf(BoundaryType.inputs), BlockGlyph.custom);
    expect(blockGlyphOf(BoundaryType.outputs), BlockGlyph.custom);
  });

  test('the palette carries each type with its sign', () {
    final entries = catalogOf(types.lock);
    expect(entries.length, types.length);
    for (final e in entries) {
      expect(e.glyph, BlockGlyph.ofType(e.type.wire), reason: e.type.wire);
    }
  });
}
