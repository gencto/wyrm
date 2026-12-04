import 'package:models/install_path.dart';

import '../../app_state.dart';
import '../../common/action.dart';
import 'choose_install_source_action.dart';
import 'retrieve_install_catalog_action.dart';

/// Add a link is opened, one intent: it starts on the official list with
/// no answer (shown at once), then reads what the site offers (shown when
/// it comes, with the read's own wait). As Add output ([output], from
/// Sites, ADR 0056) it offers the outputs only and installs through
/// `sys/upstream` ▸ `add_output`. It changes no state itself.
class OpenLinkInstallAction extends Action {
  OpenLinkInstallAction({this.output = false});

  final bool output;

  @override
  Future<AppState?> reduce() async {
    dispatchSync(
      ChooseInstallSourceAction(InstallPath.official, output: output),
    );
    await dispatchAndWait(RetrieveInstallCatalogAction());
    return null;
  }
}
