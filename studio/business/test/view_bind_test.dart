// *Bind* of the builder (docs/design/specs/views-builder.md, phase 6): the
// nodes a part can read, and a key written relative to a page's variable.
import 'package:business/wyrm/decode/view_props.dart';
import 'package:business/wyrm/views/view_bind.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wyrm_client/wyrm_client.dart';

import 'support/fake_wyrm.dart';

void main() {
  test('nodes first, then values by name; meta keys are left out', () async {
    final api = FakeWyrmApi()
      ..children_['wy/plant/downstream/s7/plc1'] = [
        Child('temp', NodeMeta()..ty = TypeCode.number),
        Child('~meta', NodeMeta()),
        Child('cpu', NodeMeta()..display = 'CPU'),
        Child(
          'mw',
          NodeMeta()
            ..ty = TypeCode.number
            ..writable = Writable.write,
        ),
      ];
    final nodes = await bindNodesUnder(api, 'wy/plant/downstream/s7/plc1');
    expect([for (final n in nodes) n.name], ['CPU', 'mw', 'temp']);
    expect(nodes.first.isValue, isFalse);
    expect(nodes.first.hasNodes, isTrue);
    expect(nodes[1].writable, isTrue);
    expect(nodes[2].key, 'wy/plant/downstream/s7/plc1/temp');
  });

  test('the tree starts with the sections: nobody answers for the root', () {
    // Seen live 2026-12-05: `children('wy/plant')` times out.
    expect(
      [for (final n in bindSectionsOf('wy/plant')) n.key],
      ['wy/plant/downstream', 'wy/plant/dataflows', 'wy/plant/storage'],
    );
    expect(bindSectionsOf('wy/plant').every((n) => !n.isValue), isTrue);
  });

  test('a key under a variable is written relative to it', () {
    const params = {'device': 'wy/plant/downstream/bacnet/sim'};
    expect(
      relativeBindKey('wy/plant/downstream/bacnet/sim/d1/temp', params),
      '{device}/temp',
    );
    expect(
      relativeBindKey('wy/plant/downstream/bacnet/sim/d1', params),
      '{device}',
    );
    expect(relativeBindKey('wy/plant/downstream/s7/x', params), isNull);
    expect(relativeBindKey('wy/plant/x', const {}), isNull);
  });

  test('a full key and a relative one both bind the property', () {
    expect(propValueOf('value', 'wy/plant/a/b')!.raw, {
      'path': '/wy/plant/a/b',
    });
    expect(propValueOf('value', '{device}/temp')!.raw, {
      'path': '{device}/temp',
    });
    expect(propValueOf('label', '{device}')!.raw, {'path': '{device}'});
    expect(propValueOf('label', '{Pump} 1')!.raw, '{Pump} 1');
    expect(propValueOf('value', '42')!.raw, 42);
    expect(propValueOf('label', '42')!.raw, '42');
    expect(propValueOf('value', ' '), isNull);
  });
}
