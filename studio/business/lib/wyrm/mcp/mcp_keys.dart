import 'dart:convert';
import 'dart:io';

import '../private_file.dart';
import 'client_proof.dart';

/// Where the keys are that Studio and its MCP clients sign with
/// ([ClientProof.keyOf]), each under the client's id. Nothing else of
/// Studio holds one: the settings keep a hash of the token, and a key does
/// not follow from it.
abstract interface class McpKeys {
  /// The key of the client [id], or null: none, or one others may read.
  List<int>? read(String id);

  /// Keeps [key]; throws when it cannot be kept private.
  void write(String id, List<int> key);
  void delete(String id);
}

/// Keys as files only their owner reads, in a folder of their own. A file
/// is checked each time it is read.
final class FileMcpKeys implements McpKeys {
  FileMcpKeys(String directory) : _folder = Directory('$directory/$folder');

  /// The folder inside the directory Studio is given.
  static const folder = 'mcp-keys';

  final Directory _folder;

  /// An id is of the letters of base64url.
  File _file(String id) => File('${_folder.path}/client-$id.key');

  @override
  List<int>? read(String id) {
    final file = _file(id);
    try {
      if (!ownerOnly(file)) {
        return null;
      }
      final key = base64.decode(file.readAsStringSync());
      return key.length == ClientProof.keyBytes ? key : null;
    } on Object {
      return null;
    }
  }

  @override
  void write(String id, List<int> key) {
    privateFolder(_folder);
    writePrivate(_file(id), base64.encode(key));
  }

  @override
  void delete(String id) {
    final file = _file(id);
    if (file.existsSync()) {
      file.deleteSync();
    }
  }
}

/// Keys for this run alone (a store in memory).
final class MemoryMcpKeys implements McpKeys {
  final _all = <String, List<int>>{};

  @override
  List<int>? read(String id) => _all[id];

  @override
  void write(String id, List<int> key) => _all[id] = key;

  @override
  void delete(String id) => _all.remove(id);
}
