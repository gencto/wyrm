import '../../app_state.dart';
import '../../common/action.dart';

/// *Let the assistant read my projects* (ADR 0058, amendment 2). Off, no
/// text of a project goes to the model, and its drafts make new projects
/// only. Kept in Studio's settings.
class SetReadsProjectsAction extends Action {
  SetReadsProjectsAction({required this.on});

  final bool on;

  /// The key of the setting in Studio's settings.
  static const key = 'assistantReadsProjects';

  @override
  Future<AppState?> reduce() async {
    await deps.settings.put(key, on);
    return on == state.assistant.readsProjects
        ? null
        : state.copyWith.assistant(readsProjects: on);
  }
}
