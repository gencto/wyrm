import 'package:models/view_artifact.dart';
import 'package:wyrm_client/wyrm_client.dart';

import '../../../common/services/interface.dart';
import '../../../wyrm/artifacts/artifact_host.dart';
import '../../../wyrm/artifacts/artifact_rules.dart';

/// What the hosts of the artifacts on screen ask of the app.
abstract class ArtifactBridgeServiceListener implements ArtifactApp {}

/// The hosts of the HTML pages on screen (ADR 0058): one [ArtifactHost] per
/// frame, all of them on the session in use. A host ends with its frame, or
/// with the session.
class ArtifactBridgeService extends DisposableServiceInterface {
  ArtifactBridgeService({required this._listener});

  final ArtifactBridgeServiceListener _listener;
  final _hosts = <ArtifactHost>{};
  WyrmApi? _api;

  /// The hosts that are open.
  int get open => _hosts.length;

  /// Uses [api] for the hosts opened from now on; those of the session
  /// before it end.
  void attach(WyrmApi api) {
    detach();
    _api = api;
  }

  /// A host for the page [artifact], whose file is [html], shown in
  /// [frame]; null when nobody is logged in, or as many
  /// pages run as may ([ArtifactLimits.frames]).
  ArtifactHost? host(ViewArtifact artifact, String html, ArtifactPage frame) {
    final api = _api;
    if (api == null || _hosts.length >= ArtifactLimits.frames) {
      return null;
    }
    late final ArtifactHost host;
    host = ArtifactHost(
      artifact: artifact,
      html: html,
      page: frame,
      api: api,
      app: _listener,
      onClosed: () => _hosts.remove(host),
    );
    _hosts.add(host);
    return host;
  }

  /// Ends every host and forgets the session.
  void detach() {
    for (final h in _hosts.toList()) {
      h.end(.ended);
    }
    _api = null;
  }

  @override
  Future<void> dispose() async {
    await super.dispose();
    detach();
  }
}
