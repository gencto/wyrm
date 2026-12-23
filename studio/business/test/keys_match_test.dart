import 'package:business/wyrm/keys.dart';
import 'package:flutter_test/flutter_test.dart';

void main() {
  test('wildcards match names, as in Zenoh', () {
    for (final (pattern, key) in [
      ('wy/s/*', 'wy/s/a'),
      ('wy/s/**', 'wy/s'),
      ('wy/s/**', 'wy/s/a/b/c'),
      ('wy/**/c', 'wy/s/a/c'),
      ('**', 'wy/s'),
      ('wy/s/**/~val', 'wy/s/a/~val'),
      ('wy/s/a/~act/*', 'wy/s/a/~act/go'),
    ]) {
      expect(keyMatches(pattern, key), isTrue, reason: '$pattern $key');
    }
  });

  test('a wildcard never stands for a `~` or `@` segment', () {
    for (final (pattern, key) in [
      ('*/*', 'a/~val'),
      ('**', '@/x'),
      ('**', 'wy/s/a/~act/go'),
      ('wy/s/a/*/*', 'wy/s/a/~act/go'),
      ('wy/s/**', 'wy/s/a/~set'),
      ('wy/s/**/go', 'wy/s/a/~act/go'),
      ('wy/s/*', 'wy/s/~meta'),
      (r'wy/s/$*', 'wy/s/a'),
      ('wy/s/a*', 'wy/s/ab'),
    ]) {
      expect(keyMatches(pattern, key), isFalse, reason: '$pattern $key');
    }
  });
}
