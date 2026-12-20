import 'package:app/mappers/icon_mappers.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:models/block_glyph.dart';
import 'package:ui/indicators/app_icon.dart';

/// The signs of the flow editor's blocks (flow-editor.md §26): each type of
/// the engine has a drawing of its own, and only a fallback shares one.
void main() {
  test('each type has its own drawing', () {
    final byIcon = <AppIcon, BlockGlyph>{};
    for (final g in BlockGlyph.values) {
      if (g.wire == null) {
        continue;
      }
      final before = byIcon[g.icon];
      expect(before, isNull, reason: '${g.name} and ${before?.name}');
      byIcon[g.icon] = g;
      expect(g.icon, isNot(AppIcon.blockGeneric), reason: g.name);
      expect(g.icon, isNot(AppIcon.blockCustom), reason: g.name);
    }
  });

  test('every drawing of a block is the sign of something', () {
    final used = {for (final g in BlockGlyph.values) g.icon};
    expect(
      [
        for (final i in AppIcon.canvas)
          if (i.name.startsWith('block') && !used.contains(i)) i.name,
      ],
      isEmpty,
    );
  });
}
