import 'dart:typed_data';

import 'package:equatable/equatable.dart';
import 'package:models/json_value.dart';
import 'package:models/view_project_content.dart';
import 'package:models/views_density.dart';
import 'package:models/workspace.dart';

import '../drafts/kept_reads.dart';

/// Whether what a client asked for is still wanted.
typedef StillWanted = bool Function();

/// What Studio's MCP server asks of the program around it (ADR 0079): the
/// window, its pages and the catalog the pages are drawn with, which
/// `business` cannot name. `app` implements it on a desktop; nothing else
/// has one, so nothing else runs the server.
abstract interface class StudioHost {
  /// The texts and schemas for those who write pages.
  Future<StudioContract> contract();

  /// What the main window shows.
  StudioScreen get screen;

  /// The workspace the rail is on.
  Workspace get workspace;

  /// Whether a dialog waits for the person.
  bool get dialogOpen;

  /// The languages Studio speaks, by their codes.
  List<String> get languages;

  /// Studio stays in the system's tray when its window closes.
  bool get inTray;

  /// Shows [place] in the main window, in front. It takes no further step
  /// once [still] says no.
  Future<void> open(StudioPlace place, {required StillWanted still});

  /// Keeps the preview window of [project] in front, or lets it go.
  Future<void> keepInFront(String project, {required bool on});

  /// The page [page] of the texts [project] as a PNG drawn at [density], its
  /// longer side at most [maxPictureSide]; null when there is no such page.
  /// A page nobody accepted gives [only]: it loads nothing from an address
  /// it names (ADR 0058), reads no key beside those and has the parts that
  /// read another marked.
  Future<Uint8List?> picture(
    ViewProjectContent project,
    String page,
    ViewsDensity density, {
    KeptReads? only,
  });
}

/// The longest side of a picture, in pixels.
const maxPictureSide = 1600;

/// What Studio and those who propose to it agree on (`contracts/studio/`),
/// as this Studio carries it.
final class StudioContract {
  const StudioContract({
    required this.rules,
    required this.draftSchema,
    required this.parts,
    required this.texts,
  });

  /// How a page's document is written, with a line for each part.
  final String rules;

  /// The JSON schema of a draft.
  final JsonMap draftSchema;

  /// Part of the catalog → the JSON schema of its properties.
  final Map<String, JsonMap> parts;

  /// Other texts by name: `example`, and `wyrm-bridge/1` as `bridge`.
  final Map<String, String> texts;
}

/// What the main window shows.
enum StudioScreen {
  /// The rail with one workspace.
  workspace('workspace'),

  /// A kept project running in Studio.
  view('view'),

  /// The inbox of drafts.
  drafts('drafts'),
  viewEditor('view_editor'),
  flowEditor('flow_editor'),

  /// The log-in, the start screen.
  signIn('sign_in'),

  /// Another page over the workspace.
  other('other');

  const StudioScreen(this.wire);

  final String wire;
}

/// Something to show in the main window.
sealed class StudioPlace extends Equatable {
  const StudioPlace();
}

final class WorkspacePlace extends StudioPlace {
  const WorkspacePlace(this.workspace);

  final Workspace workspace;

  @override
  List<Object?> get props => [workspace];
}

/// A node in Explorer, by its full key.
final class NodePlace extends StudioPlace {
  const NodePlace(this.key);

  final String key;

  @override
  List<Object?> get props => [key];
}

/// A project running in Studio, at [page] (null: its home).
final class ProjectPlace extends StudioPlace {
  const ProjectPlace(this.project, {this.page});

  final String project;
  final String? page;

  @override
  List<Object?> get props => [project, page];
}

/// The draft [id] in the inbox.
final class InboxPlace extends StudioPlace {
  const InboxPlace(this.id);

  final String id;

  @override
  List<Object?> get props => [id];
}

/// A dataflow in its editor.
final class FlowPlace extends StudioPlace {
  const FlowPlace(this.id);

  final String id;

  @override
  List<Object?> get props => [id];
}
