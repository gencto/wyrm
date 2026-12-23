import 'dart:convert';
import 'dart:math' as math;

import 'package:models/mcp_refusal.dart';
import 'package:models/view_project_content.dart';

import '../artifacts/artifact_rules.dart' show isArtifactFile;
import '../decode/draft.dart' show documentHash;
import '../decode/mcp_args.dart';
import 'project_texts.dart';
import 'studio_tool.dart';

/// Which document of which project a call reads, and from which byte.
final class DocumentAsk {
  factory DocumentAsk.of(McpArgs args) {
    final project = args.text('project', like: idPattern);
    final page = args.textOr('page', like: idPattern);
    final file = args.textOr('file', max: 64);
    if (page != null && file != null) {
      throw const ToolRefused(
        McpRefusal.invalid,
        'Give `page` or `file`, not both.',
      );
    }
    return DocumentAsk._(project, page, file, args.count('from') ?? 0);
  }

  const DocumentAsk._(this.project, this.page, this.file, this.from);

  /// The names a call may give.
  static const names = ['project', 'page', 'file', 'from'];

  final String project;

  /// A page's document, or an HTML file; neither: the manifest.
  final String? page;
  final String? file;
  final int from;
}

/// The bytes [from] to [to] of the [size] of a document: [base], its hash,
/// comes with the last part alone; before it there is more.
final class DocumentPart {
  const DocumentPart({
    required this.from,
    required this.to,
    required this.size,
    required this.text,
    this.base,
  });

  final int from;
  final int to;
  final int size;
  final String text;
  final String? base;

  Map<String, Object?> get json => {
    'from': from,
    'to': to,
    'size': size,
    if (base case final hash?) 'base': hash else 'next': to,
    'text': text,
  };
}

/// Gives the documents of projects in parts, to the clients of Studio's
/// MCP server and to the assistant in the chat. The hash a draft needs as
/// its `base` comes with the last part, and only to a reader that had every
/// part before it of the same text: nobody replaces what they have not read
/// to its end.
final class DocumentReader {
  /// The most bytes of UTF-8 of one part.
  static const maxPart = 48000;

  /// The readings kept of one reader: no reader pushes out another's.
  static const _kept = 32;

  /// The readers kept when nobody says who is still there.
  static const _readers = 64;

  /// Of each reader, the reading of what is how far; the one used last
  /// comes last.
  final _all = <String, Map<String, _Reading>>{};

  /// The part [ask] names of [texts] (null: there is no such project) for
  /// [reader]; a document of more than [max] bytes is refused. [there]: the
  /// readers that still are, the readings of the others are dropped.
  DocumentPart read(
    ViewProjectContent? texts,
    DocumentAsk ask, {
    required String reader,
    Iterable<String>? there,
    int? max,
  }) {
    if (texts == null) {
      throw const ToolRefused(McpRefusal.notFound, 'There is no such project.');
    }
    final text = _text(texts, page: ask.page, file: ask.file);
    if (text == null) {
      throw const ToolRefused(
        McpRefusal.notFound,
        'The project has no such document.',
      );
    }
    final bytes = utf8.encode(text);
    if (max != null && bytes.length > max) {
      throw ToolRefused(
        McpRefusal.tooBig,
        'The document has ${bytes.length} bytes; at most $max are read here.',
      );
    }
    final hash = documentHash(text);
    final from = ask.from;
    if (there != null) {
      final still = there.toSet();
      _all.removeWhere((id, _) => !still.contains(id));
    }
    // the reader used last comes last
    final readings = _all.remove(reader) ?? {};
    _all[reader] = readings;
    if (_all.length > _readers) {
      _all.remove(_all.keys.first);
    }
    final key = [ask.project, ask.page ?? '', ask.file ?? ''].join('\n');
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
    var to = math.min(from + maxPart, bytes.length);
    while (to < bytes.length && _inside(bytes[to])) {
      to--;
    }
    final read = had != null && had.hash == hash ? had.next : 0;
    readings[key] = _Reading(hash, math.max(to, read));
    if (readings.length > _kept) {
      readings.remove(readings.keys.first);
    }
    return DocumentPart(
      from: from,
      to: to,
      size: bytes.length,
      text: utf8.decode(bytes.sublist(from, to)),
      base: to == bytes.length ? hash : null,
    );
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
