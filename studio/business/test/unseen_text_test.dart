// Text of an author is shown to the person who decides on it: a character
// nobody sees is written as its code, and a key that has one is no key
// (ADR 0058, amendment 2).
import 'package:business/wyrm/artifacts/artifact_rules.dart';
import 'package:flutter_test/flutter_test.dart';

void main() {
  const unseen = {
    'no-break space': 0x00a0,
    'soft hyphen': 0x00ad,
    'combining grapheme joiner': 0x034f,
    'Hangul choseong filler': 0x115f,
    'Hangul jungseong filler': 0x1160,
    'Khmer inherent vowel': 0x17b4,
    'Mongolian vowel separator': 0x180e,
    'en quad': 0x2000,
    'hair space': 0x200a,
    'zero width space': 0x200b,
    'right-to-left override': 0x202e,
    'narrow no-break space': 0x202f,
    'medium mathematical space': 0x205f,
    'word joiner': 0x2060,
    'braille blank': 0x2800,
    'ideographic space': 0x3000,
    'Hangul filler': 0x3164,
    'variation selector 1': 0xfe00,
    'byte order mark': 0xfeff,
    'halfwidth Hangul filler': 0xffa0,
    'musical begin beam': 0x1d173,
    'language tag': 0xe0001,
    'tag latin small a': 0xe0061,
    'cancel tag': 0xe007f,
    'variation selector 17': 0xe0100,
  };

  for (final MapEntry(key: name, value: code) in unseen.entries) {
    test('$name is written as its code and makes no key', () {
      final c = String.fromCharCode(code);
      final hex = code.toRadixString(16);
      final written = code > 0xffff ? '\\u{$hex}' : '\\u${hex.padLeft(4, '0')}';
      expect(hasUnseen('pump${c}1'), isTrue);
      expect(shownPlain('pump${c}1'), 'pump${written}1');
      expect(isPlainSegment('pump${c}1'), isFalse);
      expect(isArtifactKey('wy/s/downstream/pump${c}1'), isFalse);
    });
  }

  test('text a person sees stays as it is', () {
    for (final text in [
      'Pump station 2',
      'Насосна станція №2',
      'ボイラー室',
      'Tank 🙂 ok',
      // the selector that makes a sign an emoji is part of what is seen
      'Warm ❤\ufe0f',
      'a_b-c.d',
    ]) {
      expect(hasUnseen(text), isFalse, reason: text);
      expect(shownPlain(text), text);
    }
  });
}
