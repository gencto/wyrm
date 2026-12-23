// The keys of Studio's MCP clients on the disk (ADR 0079 §2a): only the
// person's own files hold one, and one that others may read is no key.
import 'dart:io';

import 'package:business/redux/services/studio_mcp/studio_mcp.dart';
import 'package:business/wyrm/mcp/client_proof.dart';
import 'package:business/wyrm/mcp/mcp_keys.dart';
import 'package:business/wyrm/mcp/studio_tool.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:models/json_value.dart';
import 'package:models/mcp_client_info.dart';
import 'package:storage/storage.dart';

import 'support/mcp_desk.dart';

final class _Quiet implements StudioMcpServiceListener {
  int? port;

  @override
  void onServer({required bool moved, required bool fault, int? port}) =>
      this.port = port;

  @override
  void onClients(List<McpClientInfo> clients) {}

  @override
  Future<ToolAnswer> onCall(
    McpClientInfo client,
    StudioTool tool,
    JsonMap args,
    McpTurn turn,
  ) => throw UnimplementedError();
}

final class _Counted implements McpKeys {
  final _all = MemoryMcpKeys();
  var reads = 0;

  @override
  List<int>? read(String id) {
    reads++;
    return _all.read(id);
  }

  @override
  void write(String id, List<int> key) => _all.write(id, key);

  @override
  void delete(String id) => _all.delete(id);
}

void main() {
  late Directory dir;
  late StudioMcpService service;
  late _Quiet listener;

  setUp(() async {
    HttpOverrides.global = null;
    dir = Directory.systemTemp.createTempSync('mcp-keys');
    listener = _Quiet();
    service = StudioMcpService(
      listener: listener,
      kept: McpClients(InMemoryKeyValueStorage()),
      keys: FileMcpKeys(dir.path),
      tools: const [],
    );
    await service.attach(FakeStudioHost(), port: 0);
    await service.setOn(on: true);
  });
  tearDown(() async {
    await service.dispose();
    dir.deleteSync(recursive: true);
  });

  File keyFile() =>
      Directory('${dir.path}/${FileMcpKeys.folder}').listSync().single as File;

  Future<int> prove(String token) async {
    final client = HttpClient();
    try {
      final r = await client.get('127.0.0.1', listener.port!, '/mcp/proof');
      r.headers
        ..set('wyrm-client', ClientProof.nameOf(ClientProof.keyOf(token)))
        ..set('wyrm-nonce', '0' * 64);
      return (await r.close()).statusCode;
    } finally {
      client.close(force: true);
    }
  }

  void chmod(String mode, FileSystemEntity at) =>
      expect(Process.runSync('chmod', [mode, at.path]).exitCode, 0);

  test("a key is in a file of its owner's alone, and goes with the "
      'client', () async {
    final token = (await service.add('laptop'))!;
    expect(keyFile().statSync().mode & 0x1FF, 0x180);
    expect(keyFile().parent.statSync().mode & 0x1FF, 0x1C0);
    expect(keyFile().readAsStringSync(), isNot(contains(token)));
    expect(await prove(token), 200);

    final signer = service.signerOf(
      ClientProof.nameOf(ClientProof.keyOf(token)),
    )!;
    await service.remove(signer.client);
    expect(Directory('${dir.path}/${FileMcpKeys.folder}').listSync(), isEmpty);
    expect(await prove(token), 403);
  }, skip: Platform.isWindows);

  test('a key file others can read is refused', () async {
    final token = (await service.add('laptop'))!;
    for (final mode in ['640', '604', '620']) {
      chmod(mode, keyFile());
      expect(await prove(token), 403, reason: mode);
    }
    chmod('600', keyFile());
    expect(await prove(token), 200);

    // a link to a file somewhere else is no key either
    final file = keyFile();
    final away = file.renameSync('${dir.path}/away');
    Link(file.path).createSync(away.path);
    expect(await prove(token), 403);
  }, skip: Platform.isWindows);

  test('a kept client whose id Studio did not make is none', () async {
    final settings = InMemoryKeyValueStorage();
    final kept = McpClients(settings);
    KeptMcpClient client(String id) => KeptMcpClient(
      id: id,
      name: 'laptop',
      tokenSha256: '0' * 64,
      addedUs: 1,
    );
    // an id names a file
    await kept.write([
      for (final id in ['../../secret', 'a/b_cdefghij', '', 'Ab0-_9xyzABC'])
        client(id),
    ]);
    expect([for (final c in await kept.read()) c.id], ['Ab0-_9xyzABC']);
  });

  test('only a name of a client reads a key file, and one', () async {
    final keys = _Counted();
    final one = StudioMcpService(
      listener: _Quiet(),
      kept: McpClients(InMemoryKeyValueStorage()),
      keys: keys,
      tools: const [],
    );
    await one.attach(FakeStudioHost(), port: 0);
    await one.add('a');
    final name = ClientProof.nameOf(ClientProof.keyOf((await one.add('b'))!));
    keys.reads = 0;
    expect(one.signerOf('0' * 32), isNull);
    expect(keys.reads, 0);
    expect(one.signerOf(name), isNotNull);
    expect(keys.reads, 1);
  });

  test('a client whose key cannot be kept private is not made', () async {
    File('${dir.path}/${FileMcpKeys.folder}').writeAsStringSync('');
    await expectLater(
      service.add('laptop'),
      throwsA(isA<FileSystemException>()),
    );
    expect(
      await prove('x'),
      403,
    );
  });
}
