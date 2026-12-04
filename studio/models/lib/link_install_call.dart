import 'package:wyrm_core/wyrm_core.dart';

/// The action that installs a link (docs/links.md §5), by where it comes
/// from: one of `sys/links`, or `sys/upstream` ▸ `add_output` for an
/// output (ADR 0056).
enum LinkInstallCall implements WireName {
  /// A driver built into the broker.
  builtIn('install'),

  /// A package of the broker's repository.
  repository('install_repo'),

  /// A package zip sent whole.
  zip('install_zip'),

  /// A package zip at a URL.
  url('install_url'),

  /// A Git repository with a built package.
  git('install_git'),

  /// One WASM component sent whole.
  wasm('install_wasm'),

  /// A link backup uploaded in parts to `sys/backups`.
  backup('install_backup'),

  /// An output (a driver or a repository package whose data leaves the
  /// site), through `sys/upstream` (ADR 0056).
  addOutput('add_output');

  const LinkInstallCall(this.wire);

  @override
  final String wire;

  /// The node under `sys` it is an action of: `upstream` for an output,
  /// else `links`.
  String get node => this == addOutput ? 'upstream' : 'links';
}
