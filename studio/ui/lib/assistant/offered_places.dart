import 'package:equatable/equatable.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';

import '../shell/studio_frame.dart' show WorkspaceTab;
import '../theme/extensions/colors.dart';
import '../theme/radii.dart';
import '../theme/spacing.dart';
import '../theme/typography.dart';

/// A place of Studio the assistant proposes to open.
sealed class OfferedPlaceVm extends Equatable {
  const OfferedPlaceVm();

  String get label;
}

final class OfferedWorkspace extends OfferedPlaceVm {
  const OfferedWorkspace(this.tab);

  final WorkspaceTab tab;

  @override
  String get label => S.current.chatOpen(tab.label);

  @override
  List<Object?> get props => [tab];
}

/// A node of Explorer, by its full key.
final class OfferedNode extends OfferedPlaceVm {
  const OfferedNode(this.node);

  final String node;

  @override
  String get label => S.current.chatOpen(node);

  @override
  List<Object?> get props => [node];
}

/// A view project by its [title], on [page] (null: its first one).
final class OfferedProject extends OfferedPlaceVm {
  const OfferedProject(this.title, {this.page});

  final String title;
  final String? page;

  @override
  String get label => S.current.chatOpenView([title, ?page].join(' · '));

  @override
  List<Object?> get props => [title, page];
}

final class OfferedFlow extends OfferedPlaceVm {
  const OfferedFlow(this.id);

  final String id;

  @override
  String get label => S.current.chatOpenFlow(id);

  @override
  List<Object?> get props => [id];
}

/// The places the assistant proposes to open, a button each: Studio goes
/// nowhere until one is pressed (ADR 0058, amendment 2, §3).
class OfferedPlaces extends StatelessWidget {
  const OfferedPlaces({required this.places, this.onOpen, super.key});

  final List<OfferedPlaceVm> places;

  /// The place of this index was pressed.
  final ValueChanged<int>? onOpen;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    return Padding(
      padding: Insets.assistantCard,
      child: Wrap(
        spacing: AppSpacing.sm,
        runSpacing: AppSpacing.sm,
        children: [
          for (final (i, place) in places.indexed)
            Tooltip(
              message: place.label,
              child: Material(
                color: Colors.transparent,
                shape: RoundedRectangleBorder(
                  side: BorderSide(color: c.line2),
                  borderRadius: Radii.control,
                ),
                child: InkWell(
                  onTap: onOpen == null ? null : () => onOpen!(i),
                  borderRadius: Radii.control,
                  child: Padding(
                    padding: Insets.band,
                    child: Text(
                      place.label,
                      maxLines: 1,
                      overflow: .ellipsis,
                      style: TextStyle(fontSize: FontSizes.sm, color: c.text1),
                    ),
                  ),
                ),
              ),
            ),
        ],
      ),
    );
  }
}
