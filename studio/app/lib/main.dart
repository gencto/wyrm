import 'package:business/environment.dart';

import 'preview_app.dart';
import 'run_env.dart';

/// Studio, or one of its preview windows: `desktop_multi_window` starts a
/// window's engine with `[multiWindowArgument, <window id>, <project id>]`
/// (docs/studio.md §7.9).
Future<void> main(List<String> args) async => switch (args) {
  [multiWindowArgument, _, final project, ...] => runPreview(
    await Environment.prod(),
    project,
  ),
  _ => runEnv(await Environment.prod()),
};
