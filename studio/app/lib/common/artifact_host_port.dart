import 'package:business/redux/services/artifact_bridge/artifact_bridge.dart';
import 'package:business/wyrm/artifacts/artifact_host.dart';
import 'package:business/wyrm/artifacts/artifact_page.dart';
import 'package:business/wyrm/decode/artifact_wire.dart';
import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:material_ui/material_ui.dart';
import 'package:models/view_artifact.dart';
import 'package:ui/artifacts/artifact_port.dart';
import 'package:ui/views/view_style.dart';

/// The app's side of the HTML pages on screen (ADR 0058): a place in `ui`
/// on one end, an [ArtifactHost] of `business` on the other.
final class ArtifactHostPort implements ArtifactPort {
  const ArtifactHostPort({
    required this.bridge,
    required this.files,
    required this.here,
  });

  final ArtifactBridgeService bridge;

  /// The HTML files of the project on screen.
  final IMap<String, String> files;

  /// The project's HTML pages are drawn in this program: always in Studio,
  /// in a browser when the project allows it.
  final bool here;

  @override
  ArtifactOpened open(ArtifactVm artifact, ArtifactPlace place) {
    if (!here) {
      return const ArtifactHalted(.studioOnly);
    }
    final html = files[artifact.file];
    if (html == null) {
      return const ArtifactHalted(.noFile);
    }
    if (artifactFileFault(html) != null) {
      return const ArtifactHalted(.refused);
    }
    final host = bridge.host(
      ViewArtifact(
        file: artifact.file,
        reads: artifact.reads.lock,
        writes: artifact.writes.lock,
        queries: artifact.queries.lock,
        allowWrites: artifact.allowWrites,
      ),
      html,
      _Page(place),
    );
    return host == null
        ? const ArtifactHalted(.noRoom)
        : ArtifactRuns(_Link(host, artifactDocument(html)));
  }
}

class _Page implements ArtifactPage {
  _Page(this._place);

  final ArtifactPlace _place;

  @override
  void post(String message) => _place.post(message);

  @override
  Future<bool> ask(ArtifactAsk ask) => _place.ask(
    ArtifactAskVm(
      file: ask.file,
      key: ask.key,
      action: ask.action,
      payload: ask.payload,
    ),
  );

  @override
  void stopped(ArtifactEnd why) => _place.halt(switch (why) {
    .closed => .left,
    .flood => .flood,
    .ended => .ended,
  });
}

class _Link implements ArtifactLink {
  _Link(this._host, this.document);

  final ArtifactHost _host;

  @override
  final String document;

  @override
  void receive(String message) => _host.receive(message);

  @override
  void resized(
    Size size, {
    required ViewDensity density,
    required bool dark,
  }) => _host.resized(
    ArtifactLayout(
      width: size.width,
      height: size.height,
      density: switch (density) {
        .desktop => .desktop,
        .panel => .panel,
        .phone => .phone,
        .kiosk => .kiosk,
      },
      dark: dark,
    ),
  );

  @override
  void shown({required bool on}) => _host.shown(on: on);

  @override
  void close() => _host.end(.closed);
}
