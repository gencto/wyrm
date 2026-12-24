import 'package:business/redux/app_state.dart';
import 'package:business/redux/common/action.dart';
import 'package:business/redux/link_install/actions/back_install_step_action.dart';
import 'package:business/redux/link_install/actions/change_install_answers_action.dart';
import 'package:business/redux/link_install/actions/choose_install_source_action.dart';
import 'package:business/redux/link_install/actions/continue_install_action.dart';
import 'package:business/redux/link_install/actions/set_source_action.dart';
import 'package:business/redux/link_install/actions/set_step_action.dart';
import 'package:business/redux/view_editor/actions/import_view_page_action.dart';
import 'package:business/wyrm/artifacts/artifact_addresses.dart';
import 'package:models/install_path.dart';
import 'package:models/install_source.dart';
import 'package:models/install_step.dart';
import 'package:models/package_method.dart';
import 'package:ui/pages/link_install_data.dart';

import '../navigation/go_action.dart';
import '../navigation/show_installed_link_action.dart';
import 'files.dart';

// The steps of Add a link that need the system's file dialog: each is one
// action, started by one dispatch (studio-rules §1, §9). In `app`: the file
// pickers are the app's.

/// The link backup Add a link holds open while the wizard is on screen,
/// and the passphrase typed for it: its bytes are read from the file in
/// parts when the check and the upload need them, and are in no state.
final class HeldBackup {
  PickedFile? _file;

  /// The passphrase as it is typed; it goes to the install and nowhere
  /// else.
  var passphrase = '';

  /// The file, to read in parts; null before one is picked.
  HeldFile? get file => switch (_file) {
    final f? => HeldFile(read: f.read, size: f.size),
    null => null,
  };

  /// The passphrase, forgotten as it is handed over: it is typed on the
  /// step that installs, and goes to that one install only.
  String takePassphrase() {
    final p = passphrase;
    passphrase = '';
    return p;
  }

  /// Holds [f], closing the one held before.
  Future<void> hold(PickedFile f) async {
    await _file?.close();
    _file = f;
  }

  /// Closes the file held and forgets the passphrase (the wizard goes,
  /// or starts over).
  Future<void> close() async {
    passphrase = '';
    await _file?.close();
    _file = null;
  }
}

/// Add a link starts over on [path] (a source card, *Add another*): the
/// backup held and its passphrase are forgotten first, then every answer.
class StartInstallOverAction extends Action {
  StartInstallOverAction(this.held, this.path);

  final HeldBackup held;
  final InstallPath path;

  @override
  Future<AppState?> reduce() async {
    await held.close();
    dispatchSync(ChooseInstallSourceAction(path));
    return null;
  }
}

/// What a button under the result of an install starts ([a]), as [r]
/// reads the wizard: the new link in Explorer, back to Links, another
/// install (the backup [held] forgotten first), or back to the answers.
Action installResultAction(
  Selectors r,
  HeldBackup held,
  InstallResultAction a,
) => switch (a) {
  InstallResultAction.explorer => ShowInstalledLinkAction(r.installedLinkKey),
  InstallResultAction.links => GoAction.pop(),
  InstallResultAction.again => StartInstallOverAction(
    held,
    InstallPath.official,
  ),
  InstallResultAction.back => ChangeInstallAnswersAction(),
};

/// *Back* of Add a link, or a done step of its rail ([to]): the
/// passphrase typed on the step left is forgotten (its field comes back
/// empty), then the wizard goes back: to [to], else one step, else (on its
/// first step) off the screen. One intent, one dispatch.
class InstallBackAction extends Action {
  InstallBackAction(this.held, {this.to});

  final HeldBackup held;
  final InstallStep? to;

  @override
  AppState? reduce() {
    held.passphrase = '';
    dispatchSync(switch (to) {
      final step? => SetStepAction(step),
      null when installStep == installSteps.first => GoAction.pop(),
      null => BackInstallStepAction(),
    });
    return null;
  }
}

/// *Choose a package .zip* / *Choose a .wasm*: the file of the package's
/// [method] is picked and read whole (the broker takes it in one call).
/// Nothing when the user leaves the dialog.
class PickPackageFileAction extends Action {
  PickPackageFileAction(this.method);

  final PackageMethod method;

  @override
  Future<AppState?> reduce() async {
    final wasm = method == PackageMethod.wasm;
    final f = await pickFile(extensions: [if (wasm) 'wasm' else 'zip']);
    if (f == null) {
      return null;
    }
    try {
      final bytes = await f.read(0, f.size);
      dispatchSync(
        SetSourceAction(
          wasm
              ? InstallSource.wasm(bytes: bytes, fileName: f.name)
              : InstallSource.zip(bytes: bytes, fileName: f.name),
        ),
      );
    } finally {
      await f.close();
    }
    return null;
  }
}

/// *Choose a link backup*: a `.wyrm-link` is picked and held open in
/// [held]; only its name and size go to the store. Nothing when the user
/// leaves the dialog.
class PickLinkBackupAction extends Action {
  PickLinkBackupAction(this.held);

  final HeldBackup held;

  @override
  Future<AppState?> reduce() async {
    final f = await pickFile(extensions: const ['wyrm-link']);
    if (f == null) {
      return null;
    }
    await held.hold(f);
    dispatchSync(
      SetSourceAction(InstallSource.backup(fileName: f.name, size: f.size)),
    );
    return null;
  }
}

/// *+ HTML file…* of the views builder (ADR 0058): an HTML file is picked
/// and taken into the draft. Nothing when the user leaves the dialog.
class PickViewPageFileAction extends Action {
  PickViewPageFileAction({required this.trusts});

  /// Asks the person whether they trust the page (ADR 0058, amendment 5).
  final PageTrustAsk trusts;

  @override
  Future<AppState?> reduce() async {
    final f = await pickFile(extensions: const ['html', 'htm']);
    if (f == null) {
      return null;
    }
    try {
      await dispatchAndWait(
        ImportViewPageAction(
          name: f.name,
          size: f.size,
          read: f.read,
          trusts: trusts,
        ),
      );
    } finally {
      await f.close();
    }
    return null;
  }
}
