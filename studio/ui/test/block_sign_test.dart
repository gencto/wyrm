import 'package:flutter_test/flutter_test.dart';
import 'package:ui/flows/block_palette.dart';
import 'package:ui/indicators/app_icon.dart';

/// A block's sign stands in place of its class letters in the palette
/// (flow-editor.md §26): the letters stay as the first word of the tooltip.
void main() {
  test('the class letters of an entry with a sign are in its tooltip', () {
    const scale = PaletteEntryVm(
      title: 'Scale',
      icon: AppIcon.blockScale,
      wire: 'scale',
      description: 'out = k × in + b',
    );
    expect(scale.tip, 'FX · scale: out = k × in + b');
    const mine = PaletteEntryVm(
      title: 'mean2',
      kind: PaletteKindVm.my,
      icon: AppIcon.blockCustom,
    );
    expect(mine.tip, 'MY');
  });

  test('an entry that keeps its letters keeps its tooltip', () {
    const point = PaletteEntryVm(
      title: 'level',
      glyph: '.0',
      point: true,
      description: 'modbus/tcp-tank',
    );
    expect(point.tip, point.detail);
  });
}
