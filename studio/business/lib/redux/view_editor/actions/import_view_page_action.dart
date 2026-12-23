import 'dart:convert';

import 'package:models/error_hint.dart';
import 'package:models/error_kind.dart';

import '../../../wyrm/artifacts/artifact_import.dart';
import '../../../wyrm/artifacts/artifact_rules.dart';
import '../../../wyrm/failures.dart';
import '../../../wyrm/transfer.dart';
import '../../../wyrm/views/view_editor.dart';
import '../../app_state.dart';
import '../../common/action.dart';
import 'edit_view_draft_action.dart';

/// *+ HTML file…* of the builder (ADR 0058): the file [name] of [size]
/// bytes, read with [read], becomes a page of the draft. One Studio does
/// not take is refused with the reason.
class ImportViewPageAction extends Action {
  ImportViewPageAction({
    required this.name,
    required this.size,
    required this.read,
  });

  final String name;
  final int size;
  final PartReader read;

  @override
  Future<AppState?> reduce() async {
    // Before it is read: a file of any size may be picked.
    if (size > ArtifactLimits.fileBytes) {
      throw _refused(const .pageTooLarge());
    }
    final String html;
    try {
      html = utf8.decode(await read(0, size));
    } on FormatException {
      throw _refused(const .pageNoText());
    }
    switch (importFaultOf(state.viewEditor, html)) {
      case .empty:
        throw _refused(const .pageEmpty());
      case .tooLarge:
        throw _refused(const .pageTooLarge());
      case .forbidden:
        throw _refused(const .pageForbidden());
      case .projectFull:
        throw _refused(const .projectFull());
      case null:
        break;
    }
    await dispatchAndWait(
      EditViewDraftAction(ViewEditImportPage(name: name, html: html)),
      notify: false,
    );
    return null;
  }

  StudioException _refused(ErrorHint hint) => StudioException.hinted(
    ErrorKind.input,
    hint,
    call: const .deed(.importPage),
    thing: name,
  );
}
