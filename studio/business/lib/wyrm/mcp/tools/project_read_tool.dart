import 'dart:convert';
import 'dart:math';

import 'package:models/mcp_refusal.dart';
import 'package:models/mcp_tool_id.dart';
import 'package:models/view_project_content.dart';

import '../../artifacts/artifact_rules.dart' show isArtifactFile;
import '../../decode/draft.dart' show documentHash;
import '../../decode/mcp_args.dart';
import '../project_texts.dart';
import '../studio_host.dart';
import '../studio_tool.dart';

/// `studio_project_read`: one document of a project in parts. The hash a
/// draft needs as its `base` comes with the last part, and only to a
/// client that read every part before it of the same text: nobody replaces
/// what they have not read to its end.
final class ProjectReadTool extends StudioTool {
  ProjectReadTool();

  /// The most bytes of UTF-8 of one part.
  static const maxPart = 48000;

  /// The readings kept of one client: no client pushes out another's.
  static const _kept = 32;

  /// Of each client (its id), the reading of what is how far; the one used
  /// last comes last.
  final _all = <String, Map<String, _Reading>>{};

  @override
  McpToolId get id => .projectRead;

  @override
  String get title => 'Studio: read a document of a project';

  @override
  String get description =>
      "One document of a view project, in parts: a page's document (`page`), "
      'an HTML file (`file`), or the manifest (neither). `text` holds the '
      'bytes `from` to `to` of `size`. While there is more, `next` is what '
      '`from` must be in the next call. The last part has `base`, the hash a '
      'draft needs to change the document. `stale` means the document '
      'changed meanwhile: read it again from the start.';

  @override
  Map<String, Object?> input(StudioContract contract) => {
    'type': 'object',
    'additionalProperties': false,
    'properties': {
      for (final name in const ['project', 'page'])
        name: {'type': 'string', 'pattern': idPattern.pattern},
      'file': {'type': 'string', 'maxLength': 64},
      'from': {'type': 'integer', 'minimum': 0},
    },
    'required': ['project'],
  };

  @override
  Future<ToolAnswer> run(ToolCall call) async {
    final args = call.args;
    final project = args.text('project', like: idPattern);
    final page = args.textOr('page', like: idPattern);
    final file = args.textOr('file', max: 64);
    final from = args.count('from') ?? 0;
    if (page != null && file != null) {
      throw const ToolRefused(
        McpRefusal.invalid,
        'Give `page` or `file`, not both.',
      );
    }
    final texts = await projectTexts(call.state, call.deps, project);
    if (texts == null) {
      throw const ToolRefused(McpRefusal.notFound, 'There is no such project.');
    }
    final text = _text(texts, page: page, file: file);
    if (text == null) {
      throw const ToolRefused(
        McpRefusal.notFound,
        'The project has no such document.',
      );
    }
    final hash = documentHash(text);
    final bytes = utf8.encode(text);
    _all.removeWhere(
      (id, _) => !call.studioMcp.clients.any((c) => c.id == id),
    );
    final readings = _all[call.client.id] ??= {};
    final key = [project, page ?? '', file ?? ''].join('\n');
    final had = readings.remove(key);
    if (from > 0 && (had == null || had.hash != hash)) {
      throw const ToolRefused(
        McpRefusal.stale,
        'The document changed since its first part was read. Read it again '
        'from 0.',
      );
    }
    if (from > (had?.next ?? 0) ||
        (from < bytes.length && _inside(bytes[from]))) {
      if (had != null) {
        readings[key] = had;
      }
      throw const ToolRefused(
        McpRefusal.invalid,
        '`from` is not a `next` of this document.',
      );
    }
    var to = min(from + maxPart, bytes.length);
    while (to < bytes.length && _inside(bytes[to])) {
      to--;
    }
    final last = to == bytes.length;
    final read = had != null && had.hash == hash ? had.next : 0;
    readings[key] = _Reading(hash, max(to, read));
    if (readings.length > _kept) {
      readings.remove(readings.keys.first);
    }
    return ToolJson({
      'project': project,
      'page': ?page,
      'file': ?file,
      'from': from,
      'to': to,
      'size': bytes.length,
      if (last) 'base': hash else 'next': to,
      'text': utf8.decode(bytes.sublist(from, to)),
    });
  }

  /// [b] is inside a character, not its first byte.
  static bool _inside(int b) => b & 0xc0 == 0x80;

  static String? _text(ViewProjectContent c, {String? page, String? file}) {
    if (page == null && file == null) {
      return c.docs[c.manifest];
    }
    if (file != null) {
      // a page of its own or the file of a part: the project's either way
      return isArtifactFile(file) ? c.docs[file] : null;
    }
    final name = manifestOf(c)?.page(page!)?.doc;
    return name == null ? null : c.docs[name];
  }
}

/// A reading of one text: its [hash] and the byte read up to.
final class _Reading {
  const _Reading(this.hash, this.next);

  final String hash;
  final int next;
}
