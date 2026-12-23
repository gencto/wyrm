// The place of an HTML page in a view (ADR 0058): what runs, what stands
// there when it does not, and that nothing but the page's own file or
// declaration loads it again.
import 'dart:async';

import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';
import 'package:ui/artifacts/artifact_frame.dart';
import 'package:ui/artifacts/artifact_pane.dart';
import 'package:ui/artifacts/artifact_port.dart';
import 'package:ui/buttons/button.dart';
import 'package:ui/overlays/confirm_dialog.dart';
import 'package:ui/theme/common.dart';
import 'package:ui/views/view_style.dart';

class _Frame implements ArtifactFrame {
  _Frame({this.fault});

  final ArtifactFrameFault? fault;
  final loaded = <String>[];
  final posted = <String>[];
  final _messages = StreamController<String>.broadcast();
  final leaves = Completer<void>();
  bool? pointer;
  var gone = false;

  void say(String text) => _messages.add(text);

  @override
  final Widget view = const SizedBox.expand(key: ValueKey('frame'));

  @override
  Future<ArtifactFrameFault?> load(String document) async {
    loaded.add(document);
    return fault;
  }

  @override
  void post(String message) => posted.add(message);

  @override
  Stream<String> get messages => _messages.stream;

  @override
  Future<void> get left => leaves.future;

  @override
  void takesPointer({required bool on}) => pointer = on;

  @override
  void dispose() => gone = true;
}

class _Link implements ArtifactLink {
  final heard = <String>[];
  final sizes = <Size>[];
  final views = <bool>[];
  var closed = 0;

  @override
  String get document => 'wrapped';

  @override
  void receive(String message) => heard.add(message);

  @override
  void resized(
    Size size, {
    required ViewDensity density,
    required bool dark,
  }) => sizes.add(size);

  @override
  void shown({required bool on}) => views.add(on);

  @override
  void close() => closed++;
}

class _Port implements ArtifactPort {
  _Port({this.halted});

  ArtifactHalt? halted;
  final links = <_Link>[];
  late ArtifactPlace place;

  @override
  ArtifactOpened open(ArtifactVm artifact, ArtifactPlace place) {
    this.place = place;
    if (halted case final why?) {
      return ArtifactHalted(why);
    }
    final link = _Link();
    links.add(link);
    return ArtifactRuns(link);
  }
}

const _vm = ArtifactVm(file: 'plan.html', reads: ['wy/s/downstream/a/*']);

void main() {
  setUpAll(() => S.load(const Locale('en')));

  late _Port port;
  late List<_Frame> frames;
  ArtifactFrameFault? fault;

  setUp(() {
    port = _Port();
    frames = [];
    fault = null;
    debugArtifactPlatform = ArtifactPlatform(
      inBrowser: false,
      makeFrame: () {
        final f = _Frame(fault: fault);
        frames.add(f);
        return f;
      },
    );
    addTearDown(() => debugArtifactPlatform = null);
  });

  void inBrowser() {
    final make = debugArtifactPlatform!.makeFrame;
    debugArtifactPlatform = ArtifactPlatform(inBrowser: true, makeFrame: make);
  }

  Widget app({
    ArtifactVm vm = _vm,
    Map<String, String> files = const {'plan.html': '<p>1'},
    bool covered = false,
    bool allowed = false,
    bool scoped = true,
    Widget Function(Widget pane)? place,
  }) {
    final pane = ArtifactPane(vm: vm);
    final home = MaterialApp(
      theme: darkTheme(),
      home: Scaffold(body: place?.call(pane) ?? pane),
    );
    return scoped
        ? ArtifactScope(
            port: port,
            files: files.lock,
            inBrowser: allowed,
            covered: covered,
            child: home,
          )
        : home;
  }

  testWidgets('it runs, and hears and is heard', (tester) async {
    await tester.pumpWidget(app());
    expect(frames.single.loaded, ['wrapped']);
    expect(find.byKey(const ValueKey('frame')), findsOneWidget);
    expect(port.links.single.sizes.last, tester.getSize(find.byType(Scaffold)));
    frames.single.say('hello');
    await tester.pump();
    expect(port.links.single.heard, ['hello']);
    port.place.post('back');
    expect(frames.single.posted, ['back']);
  });

  testWidgets('only its own file or declaration starts it again', (
    tester,
  ) async {
    await tester.pumpWidget(app());
    await tester.pumpWidget(app());
    // another file of the project
    await tester.pumpWidget(
      app(files: {'plan.html': '<p>1', 'other.html': '<p>'}),
    );
    expect(frames, hasLength(1));
    await tester.pumpWidget(app(files: {'plan.html': '<p>2'}));
    expect(frames, hasLength(2));
    expect(frames.first.gone, isTrue);
    expect(port.links.first.closed, 1);
    await tester.pumpWidget(
      app(
        vm: const ArtifactVm(file: 'plan.html'),
        files: {'plan.html': '<p>2'},
      ),
    );
    expect(frames, hasLength(3));
  });

  testWidgets('every halt has its words, and no frame', (tester) async {
    final said = <String>{};
    for (final why in ArtifactHalt.values) {
      port = _Port(halted: why);
      await tester.pumpWidget(KeyedSubtree(key: ValueKey(why), child: app()));
      expect(find.text('plan.html'), findsOneWidget);
      said.add(tester.widgetList<Text>(find.byType(Text)).elementAt(1).data!);
      expect(frames, isEmpty);
    }
    expect(said, hasLength(ArtifactHalt.values.length));
  });

  testWidgets('in a browser it runs only when the project allows it, and '
      'stops when that is taken back', (tester) async {
    inBrowser();
    await tester.pumpWidget(app());
    expect(frames, isEmpty);
    expect(port.links, isEmpty);
    expect(find.text(S.current.artifactStudioOnly), findsOneWidget);
    await tester.pumpWidget(app(allowed: true));
    expect(frames, hasLength(1));
    await tester.pumpWidget(app());
    expect(frames.single.gone, isTrue);
    expect(port.links.single.closed, 1);
    expect(find.text(S.current.artifactStudioOnly), findsOneWidget);
  });

  testWidgets('with no host above it nothing runs', (tester) async {
    await tester.pumpWidget(app(scoped: false));
    expect(frames, isEmpty);
    expect(find.text(S.current.artifactUnavailable), findsOneWidget);
  });

  testWidgets('a frame that cannot be locked down is not used', (tester) async {
    fault = .notLocked;
    await tester.pumpWidget(app());
    await tester.pump();
    expect(find.text(S.current.artifactNotLocked), findsOneWidget);
    expect(frames.single.gone, isTrue);
    expect(port.links.single.closed, 1);
  });

  testWidgets('a page that leaves is stopped; a person starts it again', (
    tester,
  ) async {
    await tester.pumpWidget(app());
    frames.single.leaves.complete();
    await tester.pump();
    await tester.pump();
    expect(find.text(S.current.artifactLeft), findsOneWidget);
    expect(port.links.single.closed, 1);
    expect(frames.single.gone, isTrue);
    await tester.tap(find.byType(Button));
    await tester.pump();
    expect(frames, hasLength(2));
    // what the first frame had to say is not of this one
    expect(find.byKey(const ValueKey('frame')), findsOneWidget);
  });

  testWidgets('a write is asked in the host words, over a page that takes no '
      'pointer and is not loaded again', (tester) async {
    await tester.pumpWidget(app());
    expect(frames.single.pointer, isTrue);
    final answer = port.place.ask(
      const ArtifactAskVm(
        file: 'plan.html',
        key: 'wy/s/downstream/a/sp',
        payload: '42',
      ),
    );
    await tester.pumpAndSettle();
    expect(
      find.text('The page plan.html asks to set wy/s/downstream/a/sp to 42.'),
      findsOneWidget,
    );
    expect(frames.single.pointer, isFalse);
    await tester.pump(ConfirmDialog.settle);
    await tester.tap(find.text(S.current.viewsWrite));
    await tester.pumpAndSettle();
    expect(await answer, isTrue);
    expect(frames, hasLength(1));
    expect(frames.single.pointer, isTrue);
  });

  // The page chooses when the question appears: a press meant for the page
  // must not land on *Write*.
  group('the question of a page', () {
    const ask = ArtifactAskVm(
      file: 'plan.html',
      key: 'wy/s/downstream/a/sp',
      payload: '42',
    );

    Future<bool?> asked(WidgetTester tester, [ArtifactAskVm vm = ask]) async {
      await tester.pumpWidget(app());
      bool? said;
      unawaited(port.place.ask(vm).then((yes) => said = yes));
      // The dialog is there; no time has passed.
      await tester.pump();
      await tester.pump();
      expect(said, isNull);
      return said;
    }

    testWidgets('takes no press on Write at first, and shows it', (
      tester,
    ) async {
      bool? said;
      await tester.pumpWidget(app());
      unawaited(port.place.ask(ask).then((yes) => said = yes));
      await tester.pump();
      await tester.pump();
      final write = find.widgetWithText(Button, S.current.viewsWrite);
      expect(tester.widget<Button>(write).onPressed, isNull);
      await tester.tap(write);
      await tester.pump(
        ConfirmDialog.settle - const Duration(milliseconds: 50),
      );
      await tester.tap(write);
      await tester.pump();
      expect(said, isNull);
      expect(write, findsOneWidget);
      // Cancel is never held back.
      expect(
        tester
            .widget<Button>(find.widgetWithText(Button, S.current.viewsCancel))
            .onPressed,
        isNotNull,
      );
      await tester.pump(const Duration(milliseconds: 50));
      expect(tester.widget<Button>(write).onPressed, isNotNull);
      await tester.tap(write);
      await tester.pumpAndSettle();
      expect(said, isTrue);
    });

    testWidgets('a press that began before Write took one is none', (
      tester,
    ) async {
      bool? said;
      await tester.pumpWidget(app());
      unawaited(port.place.ask(ask).then((yes) => said = yes));
      await tester.pump();
      await tester.pump();
      final write = find.widgetWithText(Button, S.current.viewsWrite);
      final press = await tester.startGesture(tester.getCenter(write));
      await tester.pump(ConfirmDialog.settle * 2);
      await press.up();
      await tester.pumpAndSettle();
      expect(said, isNull);
      expect(write, findsOneWidget);
    });

    testWidgets('a key held down presses nothing; a new press does', (
      tester,
    ) async {
      bool? said;
      await tester.pumpWidget(app());
      await tester.sendKeyDownEvent(LogicalKeyboardKey.enter);
      unawaited(port.place.ask(ask).then((yes) => said = yes));
      await tester.pump();
      await tester.pump(ConfirmDialog.settle * 2);
      // Cancel, then Write.
      await tester.sendKeyEvent(LogicalKeyboardKey.tab);
      await tester.sendKeyEvent(LogicalKeyboardKey.tab);
      await tester.pump();
      for (var i = 0; i < 3; i++) {
        await tester.sendKeyRepeatEvent(LogicalKeyboardKey.enter);
        await tester.pump();
      }
      expect(said, isNull);
      await tester.sendKeyUpEvent(LogicalKeyboardKey.enter);
      await tester.sendKeyDownEvent(LogicalKeyboardKey.enter);
      await tester.sendKeyUpEvent(LogicalKeyboardKey.enter);
      await tester.pumpAndSettle();
      expect(said, isTrue);
    });

    testWidgets('Write stands in one place, whatever the page writes', (
      tester,
    ) async {
      final at = <Rect>[];
      for (final vm in [
        ask,
        ArtifactAskVm(
          file: 'plan.html',
          key: 'wy/s/downstream/${'a/' * 200}sp',
          payload: '"${'x' * 1020}"',
        ),
        ArtifactAskVm(
          file: 'plan.html',
          key: 'wy/s/downstream/a',
          action: 'start',
          payload: '{"a":"${r'y\n' * 300}"}',
        ),
      ]) {
        await asked(tester, vm);
        at.add(tester.getRect(find.byType(Button).last));
        await tester.pumpWidget(const SizedBox());
      }
      // *Write* and *Run* are words of the host, of two widths: the
      // button ends where it ended.
      expect({for (final r in at) (r.top, r.bottom, r.right)}, hasLength(1));
      expect(at.first.left, at[1].left);
      expect(tester.takeException(), isNull);
    });
  });

  testWidgets('a barrier press is a no, and so is a place that is gone', (
    tester,
  ) async {
    await tester.pumpWidget(app());
    const ask = ArtifactAskVm(file: 'f', key: 'k', payload: '{}', action: 'go');
    final answer = port.place.ask(ask);
    await tester.pumpAndSettle();
    await tester.tapAt(const Offset(4, 4));
    await tester.pumpAndSettle();
    expect(await answer, isFalse);
    await tester.pumpWidget(const SizedBox());
    expect(await port.place.ask(ask), isFalse);
    expect(port.links.single.closed, 1);
  });

  testWidgets('under something of the app it takes no pointer', (tester) async {
    await tester.pumpWidget(app(covered: true));
    expect(frames.single.pointer, isFalse);
  });

  testWidgets('scrolled away it says so', (tester) async {
    await tester.pumpWidget(
      app(
        place: (pane) => SingleChildScrollView(
          child: Column(
            children: [
              SizedBox(height: 200, child: pane),
              const SizedBox(height: 3000),
            ],
          ),
        ),
      ),
    );
    await tester.drag(find.byType(Scrollable), const Offset(0, -900));
    await tester.pumpAndSettle();
    expect(port.links.single.views, [false]);
    await tester.drag(find.byType(Scrollable), const Offset(0, 900));
    await tester.pumpAndSettle();
    expect(port.links.single.views, [false, true]);
    expect(frames, hasLength(1));
  });
}
