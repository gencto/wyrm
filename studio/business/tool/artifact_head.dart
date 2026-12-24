// Prints what a browser is given around an HTML page of a view (ADR 0058),
// as JSON, for `studio/tool/artifact_attacks`: the run there must use the
// policy and the script of this code, not a copy of them.
//
//   dart run tool/artifact_head.dart [<files.json>]   (from studio/business)
//
// With a file `{"<id>": "<html>"}` it also says which of those Studio does
// not draw at all (`artifactFileFault`).
import 'dart:convert';
import 'dart:io';

import 'package:business/wyrm/artifacts/artifact_page.dart';

/// Stands where the page's file goes.
const _file = '<!--wyrm-attack-file-->';

void main(List<String> args) {
  final files = args.isEmpty
      ? const <String, Object?>{}
      : jsonDecode(File(args.first).readAsStringSync()) as Map<String, Object?>;
  stdout.writeln(
    jsonEncode({
      'file': _file,
      'document': artifactDocument(_file),
      'viewerCsp': viewerCsp,
      'faults': {
        for (final MapEntry(:key, :value) in files.entries)
          if (value is String) key: artifactFileFault(value)?.name,
      },
    }),
  );
}
