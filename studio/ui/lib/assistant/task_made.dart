import 'package:equatable/equatable.dart';
import 'package:material_ui/material_ui.dart';

import 'offered_places.dart';
import 'task_draft_card.dart';

/// What [TaskMade] draws.
final class TaskMadeVm extends Equatable {
  const TaskMadeVm({this.drafts = const [], this.places = const []});

  /// The drafts of the task, and the last one that was not taken.
  final List<TaskDraftCardVm> drafts;

  /// The places the assistant proposes to open.
  final List<OfferedPlaceVm> places;

  @override
  List<Object?> get props => [drafts, places];
}

/// What the assistant made in Studio in the task on screen (ADR 0058,
/// amendment 2): a card for each draft and a button for each place it
/// proposes. In the conversation of the Assistant tab and of its drawer.
class TaskMade extends StatelessWidget {
  const TaskMade({required this.vm, this.onReview, this.onPlace, super.key});

  final TaskMadeVm vm;

  /// A draft (by its id) is opened on the Draft screen.
  final ValueChanged<String>? onReview;

  /// The place of this index is opened.
  final ValueChanged<int>? onPlace;

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: .stretch,
    children: [
      for (final d in vm.drafts) TaskDraftCard(vm: d, onReview: onReview),
      if (vm.places.isNotEmpty)
        OfferedPlaces(places: vm.places, onOpen: onPlace),
    ],
  );
}
