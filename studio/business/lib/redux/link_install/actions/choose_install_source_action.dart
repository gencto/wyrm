import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/install_path.dart';
import 'package:models/link_group.dart';

import '../../app_state.dart';
import '../../common/action.dart';
import '../models/link_install_state.dart';

/// Starts Add a link over on [path]: the step, the choice and every answer
/// are cleared; the catalog and the brokers stay. As Add output ([output],
/// ADR 0056; null: as it was) it starts on the outputs; a catalog read for
/// the other one is not kept.
class ChooseInstallSourceAction extends Action {
  ChooseInstallSourceAction(this.path, {this.output});

  final InstallPath path;
  final bool? output;

  @override
  AppState reduce() {
    final out = output ?? linkInstall.output;
    final same = out == linkInstall.output;
    return state.copyWith(
      linkInstall: LinkInstallState(
        // an output comes from the official list only
        path: out ? InstallPath.official : path,
        output: out,
        group: out ? LinkGroup.outputs : null,
        catalog: same ? linkInstall.catalog : const IListConst([]),
        targets: linkInstall.targets,
        broker: site.viewed,
      ),
    );
  }
}
