import 'package:models/block_category.dart';
import 'package:models/block_glyph.dart';
import 'package:models/block_type.dart';

/// The sign of a block of [type] (flow-editor.md §26), decoded here once
/// from the engine's name of the type: its own sign; else, for a type the
/// engine added before the editor drew one, the sign of its palette section
/// ([category], from the catalog); else [BlockGlyph.generic]. A custom
/// block, and the inputs and outputs blocks of its inside, have one sign.
BlockGlyph blockGlyphOf(BlockType type, {BlockCategory? category}) =>
    switch (type) {
      CustomType() || BoundaryType() => BlockGlyph.custom,
      EngineType(:final wire) =>
        BlockGlyph.ofType(wire) ??
            (category == null
                ? BlockGlyph.generic
                : BlockGlyph.ofCategory(category)),
    };
