// The catalog as those who write pages read it (`contracts/studio/`,
// ADR 0058 amendment 2): the file holds the schemas Studio checks with, and
// the rules say a line about each part.
import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:ui/views/catalog/wyrm_catalog.dart';

const _dir = '../../contracts/studio';

void main() {
  final file = File('$_dir/catalog.json');
  final json = const JsonEncoder.withIndent(' ').convert({
    'catalog': wyrmCatalogId,
    'parts': wyrmCatalogSchemas(),
  });
  final now = '$json\n';

  test('the catalog of the contract is the one Studio draws', () {
    if (Platform.environment['WYRM_WRITE_CONTRACT'] == '1') {
      file.writeAsStringSync(now);
    }
    expect(
      file.readAsStringSync(),
      now,
      reason:
          'run: WYRM_WRITE_CONTRACT=1 flutter test '
          'test/catalog_contract_test.dart (in studio/ui) and commit',
    );
  });

  test('the rules say a line about each part and no other', () {
    final said = [
      for (final m in RegExp(
        r'^- `(\w+)`: \S',
        multiLine: true,
      ).allMatches(File('$_dir/rules.md').readAsStringSync()))
        m.group(1),
    ];
    expect(said, wyrmPartSchemas.keys);
  });
}
