import 'package:models/draft_fault.dart';
import 'package:models/mcp_refusal.dart';
import 'package:models/studio_call_error.dart';
import 'package:models/view_check_level.dart';
import 'package:wyrm_client/wyrm_client.dart';

import '../calls.dart';
import '../drafts/draft_answer.dart';
import '../mcp/document_reader.dart';
import '../mcp/kept_projects.dart';
import '../mcp/studio_tool.dart';

// Studio's answers to the assistant's calls (`studio_result`,
// `contracts/studio/calls.json`), each within the bytes one may have.

/// The most bytes of one answer.
const maxStudioResult = 65536;

/// The most projects and the most faults one answer holds.
const _maxProjects = 200;
const _maxFaults = 40;

bool _fits(Value v) => v.toCbor().length <= maxStudioResult;

/// Why there is no result, in one of the words the agent link knows.
AgentStudioAnswer refusalAnswer(ToolRefused no) => AgentStudioAnswer.error(
  code: switch (no.why) {
    McpRefusal.locked ||
    McpRefusal.loggedOut ||
    McpRefusal.busy ||
    McpRefusal.failed => StudioCallError.closed,
    McpRefusal.notAllowed => StudioCallError.notAllowed,
    McpRefusal.notFound => StudioCallError.notFound,
    McpRefusal.tooBig => StudioCallError.tooBig,
    McpRefusal.stale => StudioCallError.stale,
    McpRefusal.invalid => StudioCallError.invalid,
  }.wire,
  message: no.text,
);

/// The projects kept here. With more than one answer holds, the last ones
/// are named without their pages (`cut`), and then left out.
Value projectsAnswer(List<KeptProject> kept) {
  final all = kept.take(_maxProjects).toList();
  Value rows(int whole, int named) => VArray([
    for (final (i, p) in all.take(named).indexed) _project(p, cut: i >= whole),
  ]);
  final whole = _most(all.length, (n) => _fits(rows(n, all.length)));
  if (whole > 0 || _fits(rows(0, all.length))) {
    return rows(whole, all.length);
  }
  return rows(0, _most(all.length, (n) => _fits(rows(0, n))));
}

/// The largest of 0…[max] that [fits]; what fits does for each smaller one.
int _most(int max, bool Function(int) fits) {
  var (low, high) = (0, max);
  while (low < high) {
    final mid = (low + high + 1) ~/ 2;
    if (fits(mid)) {
      low = mid;
    } else {
      high = mid - 1;
    }
  }
  return low;
}

Value _project(KeptProject p, {required bool cut}) {
  final titles = {
    for (final page in p.pages) ?page.artifact?.file: page.title,
  };
  return VMap({
    'id': VStr(p.entry.id),
    'title': VStr(p.entry.title),
    if (cut)
      'cut': const VBool(true)
    else ...{
      'tags': VArray([for (final t in p.entry.tags) VStr(t)]),
      'pages': VArray([
        for (final page in p.pages)
          if (page.artifact == null)
            VMap({
              'id': VStr(page.id),
              'title': VStr(page.title),
              'bytes': VInt(p.bytesOf(page.doc)),
            }),
      ]),
      'artifacts': VArray([
        for (final file in p.files)
          VMap({
            'file': VStr(file),
            'title': VStr(titles[file] ?? file),
            'bytes': VInt(p.bytesOf(file)),
          }),
      ]),
    },
  });
}

/// One part of a document.
Value partAnswer(DocumentPart part) => valueOf(part.json);

/// The button is there.
const Value offeredAnswer = VMap({'ok': VBool(true)});

/// What became of a draft: its faults, those that refuse it first, and how
/// many more there are.
Value draftAnswer(DraftAnswer answer) {
  final faults = [
    ...answer.faults.where((f) => f.level == ViewCheckLevel.bad),
    ...answer.faults.where((f) => f.level != ViewCheckLevel.bad),
  ];
  Value said(int n) => VMap({
    ...switch (answer) {
      DraftTaken(:final id) => {'ok': const VBool(true), 'id': VStr(id)},
      DraftRefused() => {'ok': const VBool(false)},
    },
    'faults': VArray([for (final f in faults.take(n)) _fault(f)]),
    if (faults.length > n) 'more': VInt(faults.length - n),
  });
  return said(
    _most(
      faults.length < _maxFaults ? faults.length : _maxFaults,
      (n) => _fits(said(n)),
    ),
  );
}

Value _fault(DraftFault f) => VMap({
  'level': VStr(f.level.name),
  'text': VStr(f.text),
  if (f.change case final i?) 'change': VInt(i),
  if (f.at case final at?) 'at': VStr(at),
  if (f.part case final part?) 'part': VStr(part),
  if (f.key case final key?) 'key': VStr(key),
});
