import 'dart:async';

import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';

import '../buttons/button.dart';
import '../overlays/confirm_dialog.dart';
import '../theme/extensions/colors.dart';
import '../theme/radii.dart';
import '../theme/spacing.dart';
import '../theme/typography.dart';
import '../views/view_edit_scope.dart';
import '../views/view_style.dart';
import 'artifact_frame.dart';
import 'artifact_port.dart';

/// Makes the frame of a page; null where there is none.
typedef ArtifactFrameMaker = ArtifactFrame? Function();

/// Where frames are made: this platform, or the one a test plays.
final class ArtifactPlatform {
  const ArtifactPlatform({required this.inBrowser, required this.makeFrame});

  final bool inBrowser;
  final ArtifactFrameMaker makeFrame;
}

const _here = ArtifactPlatform(
  inBrowser: artifactFrameInBrowser,
  makeFrame: artifactFrame,
);

/// The platform a test plays; a release build does not read it.
@visibleForTesting
ArtifactPlatform? debugArtifactPlatform;

ArtifactPlatform get _platform {
  var platform = _here;
  assert(() {
    platform = debugArtifactPlatform ?? _here;
    return true;
  }(), 'set by a test only');
  return platform;
}

/// The place of an HTML page in a view (ADR 0058): it runs in a frame of
/// its own and reaches the broker only through the app's host
/// ([ArtifactScope]). What does not run is a card that says why. In the
/// builder nothing runs: the card names the file.
class ArtifactPane extends StatefulWidget {
  const ArtifactPane({required this.vm, super.key});

  final ArtifactVm vm;

  @override
  State<ArtifactPane> createState() => _ArtifactPaneState();
}

class _ArtifactPaneState extends State<ArtifactPane> implements ArtifactPlace {
  ArtifactScope? _scope;
  ArtifactFrame? _frame;
  ArtifactLink? _link;
  ArtifactHalt? _halt;
  StreamSubscription<String>? _messages;
  ScrollPosition? _scroll;
  String? _html;
  bool? _allowed;
  var _editing = false;
  var _shown = true;

  /// Counts the starts, so an answer of a frame that is gone is not heard.
  var _run = 0;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    _editing = ViewEditScope.maybeOf(context) != null;
    _scope = ArtifactScope.maybeOf(context);
    final scroll = Scrollable.maybeOf(context)?.position;
    if (scroll != _scroll) {
      _scroll?.removeListener(_look);
      _scroll = scroll?..addListener(_look);
    }
    final html = _scope?.files[widget.vm.file];
    final allowed = _scope?.inBrowser;
    if (_run == 0 || html != _html || allowed != _allowed) {
      _html = html;
      _allowed = allowed;
      _start();
    }
  }

  @override
  void didUpdateWidget(ArtifactPane old) {
    super.didUpdateWidget(old);
    if (old.vm != widget.vm) {
      _html = _scope?.files[widget.vm.file];
      _start();
    }
  }

  @override
  void dispose() {
    _scroll?.removeListener(_look);
    _stop();
    super.dispose();
  }

  void _stop() {
    _run++;
    unawaited(_messages?.cancel());
    _messages = null;
    _link?.close();
    _link = null;
    _frame?.dispose();
    _frame = null;
  }

  void _start() {
    _stop();
    _halt = null;
    final scope = _scope;
    if (_editing) {
      return;
    }
    if (scope == null) {
      _halt = .unavailable;
      return;
    }
    // The one place an HTML page gets a frame, whichever way its project
    // was opened: in a browser only when the project allows it.
    final platform = _platform;
    if (platform.inBrowser && !scope.inBrowser) {
      _halt = .studioOnly;
      return;
    }
    switch (scope.port.open(widget.vm, this)) {
      case ArtifactHalted(:final why):
        _halt = why;
      case ArtifactRuns(:final link):
        final frame = platform.makeFrame();
        if (frame == null) {
          link.close();
          _halt = .unavailable;
          return;
        }
        _link = link;
        _frame = frame;
        _messages = frame.messages.listen(link.receive);
        unawaited(_follow(frame, link, _run));
    }
  }

  Future<void> _follow(ArtifactFrame frame, ArtifactLink link, int run) async {
    final left = frame.left.then((_) {
      if (run == _run) {
        halt(.left);
      }
    });
    final fault = await frame.load(link.document);
    if (fault != null && run == _run) {
      halt(switch (fault) {
        .unavailable => .unavailable,
        .notLocked => .notLocked,
      });
    }
    await left;
  }

  /// Tells the host whether the place is on screen.
  void _look() {
    final box = context.findRenderObject();
    final port = Scrollable.maybeOf(context)?.context.findRenderObject();
    if (box is! RenderBox || port is! RenderBox || !box.hasSize) {
      return;
    }
    final at = box.localToGlobal(Offset.zero, ancestor: port) & box.size;
    final shown = at.overlaps(Offset.zero & port.size);
    if (shown != _shown) {
      _shown = shown;
      _link?.shown(on: shown);
    }
  }

  @override
  void post(String message) => _frame?.post(message);

  @override
  Future<bool> ask(ArtifactAskVm ask) async {
    if (!mounted) {
      return false;
    }
    final s = S.current;
    final action = ask.action;
    return ConfirmDialog.ask(
      context,
      title: action == null ? s.viewsConfirmSetTitle : s.viewsConfirmRunTitle,
      message: action == null
          ? s.artifactAskSet(ask.file, ask.key, ask.payload)
          : s.artifactAskRun(ask.file, action, ask.key, ask.payload),
      confirm: action == null ? s.viewsWrite : s.viewsRun,
      cancel: s.viewsCancel,
      // The page chose the moment and the text.
      unasked: true,
    );
  }

  @override
  void halt(ArtifactHalt why) {
    if (mounted) {
      setState(() {
        _stop();
        _halt = why;
      });
    }
  }

  @override
  Widget build(BuildContext context) {
    final frame = _frame;
    final link = _link;
    if (frame == null || link == null) {
      return _Card(
        file: widget.vm.file,
        text: switch (_halt) {
          null => S.current.artifactInBuilder,
          final h => _textOf(h),
        },
        onReload: switch (_halt) {
          .flood || .left || .noRoom || .ended => () => setState(_start),
          _ => null,
        },
      );
    }
    // Under a dialog the page gets no press: the pointer of a platform
    // view does not ask what lies over it.
    frame.takesPointer(
      on:
          (ModalRoute.of(context)?.isCurrent ?? true) &&
          !(_scope?.covered ?? false),
    );
    final density = ViewScope.densityOf(context);
    final dark = Theme.of(context).brightness == .dark;
    return LayoutBuilder(
      builder: (context, box) {
        link.resized(box.biggest, density: density, dark: dark);
        return Semantics(
          label: S.current.artifactLabel(widget.vm.file),
          child: frame.view,
        );
      },
    );
  }

  static String _textOf(ArtifactHalt why) {
    final s = S.current;
    return switch (why) {
      .noFile => s.artifactNoFile,
      .refused => s.artifactRefused,
      .studioOnly => s.artifactStudioOnly,
      .unavailable => s.artifactUnavailable,
      .notLocked => s.artifactNotLocked,
      .noRoom => s.artifactNoRoom,
      .flood => s.artifactFlood,
      .left => s.artifactLeft,
      .ended => s.artifactEnded,
    };
  }
}

class _Card extends StatelessWidget {
  const _Card({required this.file, required this.text, this.onReload});

  final String file;
  final String text;
  final VoidCallback? onReload;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final d = ViewScope.densityOf(context);
    return Container(
      padding: EdgeInsets.all(d.pad),
      decoration: BoxDecoration(
        color: c.ground2,
        borderRadius: Radii.card,
        border: .all(color: c.line2),
      ),
      child: Center(
        child: SingleChildScrollView(
          child: Column(
            mainAxisSize: .min,
            spacing: AppSpacing.sm,
            children: [
              Text(
                file,
                textAlign: .center,
                style: boardText(
                  size: FontSizes.md,
                  color: c.text2,
                  code: true,
                ),
              ),
              Text(
                text,
                textAlign: .center,
                style: boardText(size: FontSizes.md, color: c.text3),
              ),
              if (onReload case final reload?)
                Button.quiet(
                  label: S.current.artifactReload,
                  onPressed: reload,
                  size: .small,
                ),
            ],
          ),
        ),
      ),
    );
  }
}
