import 'package:fast_immutable_collections/fast_immutable_collections.dart';

import '../../../wyrm/artifacts/artifact_rules.dart';
import '../../common/action.dart';

/// An action that opens a project whose HTML pages (ADR 0058) the site may
/// forbid to set values.
mixin ReadsSiteWrites on Action {
  /// The switch of the site; null when none of [docs] is an HTML file, and
  /// then the gateway is not asked.
  Future<bool?> siteWritesFor(IMap<String, String> docs) async =>
      docs.keys.any(isArtifactFile) ? await deps.artifactWrites() : null;
}
