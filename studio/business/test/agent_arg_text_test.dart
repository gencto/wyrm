import 'dart:typed_data';

import 'package:business/wyrm/mappers/agent_task_mapper.dart';
import 'package:flutter_test/flutter_test.dart';

/// A plan step's argument as the Assistant shows it: read once into its
/// typed cases (studio-rules §8), written whole.
void main() {
  test('a text as it is, anything else as JSON, bytes as their length', () {
    expect(argText('plc1'), 'plc1');
    expect(argText(502), '502');
    expect(argText(true), 'true');
    expect(argText(null), 'null');
    expect(argText(const [1, 'a']), '[1,"a"]');
    expect(
      argText({
        'name': 'x',
        'data': Uint8List.fromList([1, 2, 3]),
      }),
      '{"name":"x","data":"<3 bytes>"}',
    );
    expect(argText(Uint8List.fromList([1])), '"<1 bytes>"');
  });
}
