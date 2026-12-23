// What Studio's MCP server tells those who write pages is what
// `contracts/studio` says (ADR 0079): the app ships copies.
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';

void main() {
  for (final name in [
    'rules.md',
    'example.a2ui.jsonl',
    'draft.schema.json',
    'bridge.md',
    'example.html',
  ]) {
    test('$name is the one of the contract', () {
      expect(
        File('assets/studio/$name').readAsStringSync(),
        File('../../contracts/studio/$name').readAsStringSync(),
        reason: 'copy contracts/studio/$name to studio/app/assets/studio',
      );
    });
  }
}
