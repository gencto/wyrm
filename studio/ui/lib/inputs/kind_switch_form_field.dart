import 'package:material_ui/material_ui.dart';

import '../models/value_changed.dart';
import '../theme/extensions/colors.dart';
import '../theme/radii.dart';
import '../theme/sizes.dart';
import '../theme/spacing.dart';
import '../theme/typography.dart';

/// The kind of account a password log-in names (company-signin.md §1,
/// board `SignIn`): the company directories and the gateway's own local
/// accounts, side by side in equal parts. Its items are data: the gateway
/// names its directories, and the page words the local one.
///
/// A track `ground2` bordered `line2`, radius 10, padding 4; a kind 44
/// high, radius 8, 13 in `text2` — the chosen one in ember on `emberTint`.
class KindSwitchFormField extends StatelessWidget {
  const KindSwitchFormField({required this.vm, super.key});

  /// A directory's id, or null for the gateway's own local accounts.
  final ChoiceVm<String?> vm;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    return Container(
      padding: Insets.kindTrack,
      decoration: BoxDecoration(
        color: c.ground2,
        borderRadius: Radii.card,
        border: .all(color: c.line2),
      ),
      child: Row(
        spacing: AppSpacing.kinds,
        children: [
          for (final item in vm.items)
            Expanded(
              child: _Kind(
                label: item.label,
                selected: item.value == vm.value,
                onTap: vm.enabled ? () => vm.onChanged(item.value) : null,
              ),
            ),
        ],
      ),
    );
  }
}

class _Kind extends StatelessWidget {
  const _Kind({
    required this.label,
    required this.selected,
    required this.onTap,
  });

  final String label;
  final bool selected;
  final VoidCallback? onTap;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    return Semantics(
      button: true,
      selected: selected,
      enabled: onTap != null,
      child: Material(
        color: selected ? c.emberTint : Colors.transparent,
        clipBehavior: .antiAlias,
        shape: RoundedRectangleBorder(
          borderRadius: Radii.control,
          side: selected ? BorderSide(color: c.emberLine) : .none,
        ),
        child: InkWell(
          onTap: selected ? null : onTap,
          child: Container(
            height: AppSizes.kindSegment,
            padding: Insets.control,
            alignment: .center,
            child: Text(
              label,
              maxLines: 1,
              overflow: .ellipsis,
              style: TextStyle(
                fontFamily: AppFonts.sans,
                fontSize: FontSizes.md,
                color: selected ? c.emberSoft : c.text2,
              ),
            ),
          ),
        ),
      ),
    );
  }
}
