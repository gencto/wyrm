import 'package:equatable/equatable.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';

import '../inputs/switch_row.dart';
import '../models/value_changed.dart';
import '../theme/extensions/colors.dart';
import '../theme/spacing.dart';
import '../theme/typography.dart';

/// Where *Allow setting values* of an HTML page stands.
enum ArtifactAllow {
  off,
  on,

  /// It was given for other bytes than the file has now.
  changed,

  /// The page declares no key to set.
  noWrites,

  /// The project has no such file.
  noFile,

  /// The site forbids it (`gateway.artifacts.writes`).
  forbidden,
}

/// What the project declares for an HTML page, as the builder's inspector
/// shows it.
final class ArtifactDeclarationVm extends Equatable {
  const ArtifactDeclarationVm({
    required this.file,
    required this.reads,
    required this.writes,
    required this.queries,
    required this.allow,
  });

  final String file;
  final List<String> reads;
  final List<String> writes;
  final List<String> queries;
  final ArtifactAllow allow;

  @override
  List<Object?> get props => [file, reads, writes, queries, allow];
}

/// The declaration of an HTML page and the one thing a person sets of it:
/// *Allow setting values*.
class ArtifactDeclaration extends StatelessWidget {
  const ArtifactDeclaration({
    required this.vm,
    required this.onAllow,
    super.key,
  });

  final ArtifactDeclarationVm vm;
  final ValueChanged<bool> onAllow;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final s = S.current;
    List<Widget> keys(String label, List<String> all) => [
      Text(
        label,
        style: TextStyle(fontSize: FontSizes.md, color: c.text3),
      ),
      for (final k in all.isEmpty ? [s.viewEdArtifactNone] : all)
        Text(
          k,
          style: mono(size: FontSizes.sm, color: c.text1),
        ),
      Gaps.sm,
    ];
    return Column(
      crossAxisAlignment: .stretch,
      spacing: AppSpacing.xs,
      children: [
        ...keys(s.viewEdArtifactReads, vm.reads),
        if (vm.queries.isNotEmpty) ...keys(s.viewEdArtifactQueries, vm.queries),
        ...keys(s.viewEdArtifactWrites, vm.writes),
        SwitchRow(
          key: const ValueKey('artifact-allow'),
          title: s.viewEdArtifactAllow,
          description: vm.allow == .changed
              ? s.viewEdArtifactChanged
              : s.viewEdArtifactAllowNote,
          disabledReason: switch (vm.allow) {
            .noWrites => s.viewEdArtifactNoWrites,
            .noFile => s.viewEdArtifactNoFile(vm.file),
            .forbidden => s.viewEdArtifactForbidden,
            .off || .on || .changed => null,
          },
          vm: FieldVm(
            value: vm.allow == .on,
            enabled: switch (vm.allow) {
              .noWrites || .noFile || .forbidden => false,
              .off || .on || .changed => true,
            },
            onChanged: onAllow,
          ),
        ),
      ],
    );
  }
}
