// The viewer servers of a gateway (ADR 0078, amendment 1): the bytes a
// viewer server signs, the answers and the refusal codes.
import 'dart:typed_data';

import 'package:test/test.dart';
import 'package:wyrm_client/wyrm_client.dart';

const _viewer = <String, Value>{
  'id': VStr('00112233445566778899aabbccddeeff'),
  'name': VStr('Studio on the desk'),
  'names': VArray([VStr('desk.plant.example'), VStr('10.0.0.7')]),
  'port': VInt(8481),
  'by': VStr('user:olena'),
  'at': VInt(1766448000),
  'enabled': VBool(true),
  'key_sha256': VStr('ab12'),
};

void main() {
  test('the signed bytes are the vector of ADR 0078', () {
    final m = viewerRequestMessage(
      site: 's',
      id: '00112233445566778899aabbccddeeff',
      time: 1766448000,
      address: '10.0.0.7',
      method: 'GET',
      target: '/api/me',
    );
    const vector =
        '87 75 7779726d2d7669657765722d726571756573742f31 61 73 '
        '7820 3030313132323333343435353636373738383939616162626363646465656666 '
        '1a 6949db80 68 31302e302e302e37 63 474554 67 2f6170692f6d65';
    expect(
      m.map((b) => b.toRadixString(16).padLeft(2, '0')).join(),
      vector.replaceAll(' ', ''),
    );
  });

  test('a record, a registration and a scope decode', () {
    final list = GatewayViewer.listFromValue(const VArray([VMap(_viewer)]));
    expect(list.single.names, ['desk.plant.example', '10.0.0.7']);
    final done = ViewerRegistered.fromValue(
      VMap({
        'viewer': const VMap(_viewer),
        'certificate': const VStr('PEM'),
        'ca': VBytes(Uint8List.fromList([1, 2])),
        'not_after': const VInt(7),
      }),
    );
    expect(done.viewer, list.single);
    expect(done.issue.notAfter, 7);
    expect(
      ViewerScope.fromValue(
        const VMap({'project': VStr('pumps'), 'write': VBool(false)}),
      ),
      const ViewerScope(project: 'pumps', write: false),
    );
    expect(
      () => GatewayViewer.listFromValue(const VArray([VMap({})])),
      throwsA(isA<DecodeError>()),
    );
  });

  test('a refusal carries its typed code and the name it refuses', () {
    final e = WyrmException.fromError(
      VMap({
        'status': VInt(Status.invalidMessage.code),
        'message': const VStr('no'),
        'code': const VStr('name_refused'),
        'name': const VStr('localhost'),
      }),
    );
    expect(e.viewerRefusal, ViewerRefusal.nameRefused);
    expect(e.facts.name, 'localhost');
  });

  test('an older gateway has no flag', () {
    const none = GatewayFeatures();
    expect((none.viewers, none.viewerSession), (false, false));
    final f = GatewayFeatures.fromValue(
      const VMap({'viewers': VBool(true), 'viewer_session': VBool(true)}),
      'features',
    );
    expect((f.viewers, f.viewerSession), (true, true));
  });
}
