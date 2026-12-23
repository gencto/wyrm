import 'package:equatable/equatable.dart';
import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:flutter/widgets.dart';

import '../views/view_style.dart';

/// An HTML page as its place in a view declares it (ADR 0058): its file,
/// what it may read, write and query, and the bytes a person allowed to
/// set values.
final class ArtifactVm extends Equatable {
  const ArtifactVm({
    required this.file,
    this.reads = const [],
    this.writes = const [],
    this.queries = const [],
    this.allowWrites,
  });

  final String file;
  final List<String> reads;
  final List<String> writes;
  final List<String> queries;

  /// The SHA-256 of the file it was given for; null: not given.
  final String? allowWrites;

  @override
  List<Object?> get props => [file, reads, writes, queries, allowWrites];
}

/// A write a page asks for, in the host's words.
final class ArtifactAskVm extends Equatable {
  const ArtifactAskVm({
    required this.file,
    required this.key,
    required this.payload,
    this.action,
  });

  final String file;
  final String key;

  /// The action to run; null: a value is set.
  final String? action;

  /// The value or the arguments as JSON.
  final String payload;

  @override
  List<Object?> get props => [file, key, action, payload];
}

/// What stands in the place of an artifact that does not run.
enum ArtifactHalt {
  /// The project has no such file.
  noFile,

  /// The file is not one Studio draws: empty, too large, a frame in it, or
  /// WebRTC named in it.
  refused,

  /// The project does not allow its HTML pages in a browser.
  studioOnly,

  /// No frame on this platform.
  unavailable,

  /// The web view cannot be locked down.
  notLocked,

  /// As many pages run as may, or nobody is logged in.
  noRoom,

  /// The page sent too much.
  flood,

  /// The page left its document.
  left,

  /// The session ended.
  ended,
}

/// What the host tells the place its page runs in.
abstract interface class ArtifactPlace {
  /// Hands [message] to the page.
  void post(String message);

  /// Asks the person; false: no, or the place is gone.
  Future<bool> ask(ArtifactAskVm ask);

  /// The page must not run on.
  void halt(ArtifactHalt why);
}

/// The host of one running page, as its place uses it.
abstract interface class ArtifactLink {
  /// The document for the frame: the policy, `wyrm.js`, the file.
  String get document;

  /// A text the page sent.
  void receive(String message);

  /// The frame's size and look.
  void resized(Size size, {required ViewDensity density, required bool dark});

  /// The frame is on screen, or was scrolled away.
  void shown({required bool on});

  /// The frame is gone.
  void close();
}

/// How the app answers a place that wants to run an artifact.
sealed class ArtifactOpened {
  const ArtifactOpened();
}

final class ArtifactRuns extends ArtifactOpened {
  const ArtifactRuns(this.link);

  final ArtifactLink link;
}

final class ArtifactHalted extends ArtifactOpened {
  const ArtifactHalted(this.why);

  final ArtifactHalt why;
}

/// The app's side of the artifacts on screen: it has the files and the
/// session.
abstract interface class ArtifactPort {
  ArtifactOpened open(ArtifactVm artifact, ArtifactPlace place);
}

/// Gives the artifacts below it the app's [port]. Without one they do not
/// run (a test, the builder).
class ArtifactScope extends InheritedWidget {
  const ArtifactScope({
    required this.port,
    required this.files,
    required this.inBrowser,
    required super.child,
    this.covered = false,
    super.key,
  });

  /// Something of the app lies over everything: no page takes the pointer.
  final bool covered;

  final ArtifactPort port;

  /// The HTML files of the project on screen, by name: a place opens its
  /// page again when its file changed.
  final IMap<String, String> files;

  /// The project allows its HTML pages in a browser.
  final bool inBrowser;

  static ArtifactScope? maybeOf(BuildContext context) =>
      context.dependOnInheritedWidgetOfExactType<ArtifactScope>();

  @override
  bool updateShouldNotify(ArtifactScope old) =>
      old.files != files ||
      old.inBrowser != inBrowser ||
      old.covered != covered;
}
