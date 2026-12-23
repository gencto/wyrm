import 'package:async_redux/async_redux.dart';
import 'package:business/redux/app_state.dart';
import 'package:business/redux/services/artifact_bridge/artifact_bridge.dart';
import 'package:business/wyrm/artifacts/artifact_rules.dart';
import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:material_ui/material_ui.dart';
import 'package:ui/artifacts/artifact_port.dart';

import '../common/artifact_host_port.dart';

/// Gives the HTML pages below it (ADR 0058) their files and their host.
/// Above the app of the main window, of a preview and of the viewer.
class ArtifactScopeConnector extends StatelessWidget {
  const ArtifactScopeConnector({
    required this.bridge,
    required this.child,
    super.key,
  });

  final ArtifactBridgeService bridge;
  final Widget child;

  @override
  Widget build(BuildContext context) => StoreConnector<AppState, _Vm>(
    debug: this,
    vm: () => _Factory(this),
    builder: (context, vm) => ArtifactScope(
      port: ArtifactHostPort(bridge: bridge, files: vm.files),
      files: vm.files,
      inBrowser: vm.inBrowser,
      covered: vm.covered,
      child: child,
    ),
  );
}

class _Factory extends VmFactory<AppState, ArtifactScopeConnector, _Vm>
    with Selectors {
  _Factory(super._connector);

  @override
  _Vm fromStore() => _Vm(
    files: views.docs.where((name, _) => isArtifactFile(name)),
    inBrowser: views.artifactsInBrowser,
    covered: device.stepUp != null,
  );
}

class _Vm extends Vm {
  _Vm({required this.files, required this.inBrowser, required this.covered})
    : super(equals: [files, inBrowser, covered]);

  final IMap<String, String> files;
  final bool inBrowser;
  final bool covered;
}
