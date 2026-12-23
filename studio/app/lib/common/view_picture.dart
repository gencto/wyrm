import 'dart:async';
import 'dart:math' as math;
import 'dart:typed_data';
import 'dart:ui' as ui;

import 'package:business/dependencies.dart';
import 'package:business/redux/app_state.dart';
import 'package:business/redux/services/view_bridge/view_bridge.dart';
import 'package:business/wyrm/decode/view_doc.dart';
import 'package:business/wyrm/drafts/kept_reads.dart';
import 'package:business/wyrm/mcp/project_texts.dart';
import 'package:business/wyrm/mcp/studio_host.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter_localizations/flutter_localizations.dart'
    show GlobalWidgetsLocalizations;
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';
import 'package:models/view_key_state.dart';
import 'package:models/view_project_content.dart';
import 'package:models/views_density.dart';
import 'package:ui/artifacts/artifact_pane.dart';
import 'package:ui/artifacts/artifact_port.dart';
import 'package:ui/theme/common.dart';
import 'package:ui/theme/extensions/colors.dart';
import 'package:ui/views/view_style.dart';
import 'package:ui/views/view_surface.dart';
import 'package:wyrm_client/wyrm_client.dart' show WyrmApi;

import 'trend.dart';

/// The page [page] of the texts [project] as a PNG, drawn beside the
/// windows (ADR 0079, `studio_screenshot`): nothing on screen changes, it
/// works while the window is hidden, and nothing in it acts. Its values
/// are read by a bridge of its own, with the rights of the session. A page
/// nobody accepted gives [only]: it reads no key beside those, marks the
/// parts that name another, and loads nothing from an address it names.
/// Null when there is no such page.
Future<Uint8List?> pictureOfPage(
  AppState state,
  AppDependencies deps,
  ViewProjectContent project,
  String page,
  ViewsDensity density, {
  KeptReads? only,
}) async {
  final def = manifestOf(project)?.page(page);
  final text = def == null ? null : project.docs[def.doc];
  if (def == null || text == null) {
    return null;
  }
  // An HTML page runs in no picture: with no host around it, its place is a
  // card with the name of the file.
  final html = def.artifact;
  final doc = parseViewDoc(html == null ? text : '');
  final all = bindingsOf(doc);
  final reads = only?.shown(all) ?? PictureReads(bindings: all);
  final network = only == null;
  final values = _Values()..data.addAll(reads.examples);
  if (deps.session case final session?) {
    await values.read(reads.bindings, session.api);
  }
  final (size, drawn) = switch (density) {
    .auto || .desktop => (const Size(1280, 800), ViewDensity.desktop),
    .panel => (const Size(1024, 768), ViewDensity.panel),
    .phone => (const Size(400, 800), ViewDensity.phone),
    .kiosk => (const Size(1280, 720), ViewDensity.kiosk),
  };
  final dark = switch (SelectTheme(state).mode) {
    .dark => true,
    .light => false,
    .system =>
      WidgetsBinding.instance.platformDispatcher.platformBrightness == .dark,
  };
  final off = _OffScreen(
    _Page(
      dark: dark,
      locale: Locale(SelectLanguage(state).locale),
      child: html == null
          ? ViewSurface(
              surfaceId: doc.surfaceId ?? '',
              messages: doc.lines,
              data: values.data,
              density: drawn,
              format: trendFormat(),
              network: network,
              withheld: reads.withheld,
              onAction: (_) {},
            )
          : ViewScope(
              density: drawn,
              format: trendFormat(),
              network: network,
              child: ArtifactPane(vm: ArtifactVm(file: html.file)),
            ),
    ),
    size,
  );
  try {
    await off.settle();
    await off.grow(maxPictureSide.toDouble());
    return await off.png();
  } finally {
    off.dispose();
  }
}

/// What a page needs around it, as the app's own window gives it.
class _Page extends StatelessWidget {
  const _Page({required this.dark, required this.locale, required this.child});

  final bool dark;
  final Locale locale;
  final Widget child;

  @override
  Widget build(BuildContext context) => Directionality(
    textDirection: .ltr,
    child: Localizations(
      locale: locale,
      delegates: const [
        S.delegate,
        GlobalMaterialLocalizations.delegate,
        GlobalWidgetsLocalizations.delegate,
      ],
      child: Theme(
        data: dark ? darkTheme() : lightTheme(),
        child: Overlay(
          initialEntries: [
            OverlayEntry(
              builder: (context) => Material(
                color: context.colors.ground0,
                child: child,
              ),
            ),
          ],
        ),
      ),
    ),
  );
}

/// The values of a page, read once for its picture.
class _Values implements ViewBridgeServiceListener {
  final data = <String, Object?>{};
  final _known = <String>{};
  var _changes = 0;

  /// The longest a picture waits for the values of its page.
  static const _patience = Duration(seconds: 3);
  static const _step = Duration(milliseconds: 100);

  /// How many quiet steps mean that no more comes (rows of a template
  /// arrive after its list).
  static const _quiet = 4;

  Future<void> read(ViewBindings bindings, WyrmApi api) async {
    if (bindings.read.isEmpty) {
      return;
    }
    final bridge = ViewBridgeService(listener: this)
      ..attach(api)
      ..sync(bindings);
    try {
      var still = 0;
      var seen = 0;
      for (
        var waited = Duration.zero;
        waited < _patience &&
            (still < _quiet || !_known.containsAll(bindings.read));
        waited += _step
      ) {
        await Future<void>.delayed(_step);
        still = seen == _changes ? still + 1 : 0;
        seen = _changes;
      }
    } finally {
      bridge.flush();
      await bridge.dispose();
    }
  }

  @override
  void onData(Map<String, Object?> changed) {
    _changes++;
    for (final MapEntry(key: path, :value) in changed.entries) {
      if (value != null) {
        data[path] = value;
        _known.add(path.substring(1));
      } else {
        data.removeWhere((k, _) => k == path || k.startsWith('$path/'));
      }
    }
  }

  @override
  void onKeys(Map<String, ViewKeyState> states) {
    _changes++;
    for (final MapEntry(:key, value: state) in states.entries) {
      if (state != const ViewKeyState.ok()) {
        _known.add(key);
      }
    }
  }

  @override
  void onChildren(String key, List<String> names) {}
}

/// A widget built, laid out and painted by a pipeline of its own: no
/// window shows it, and it needs no frame of one.
class _OffScreen {
  _OffScreen(Widget child, this._size) {
    _pipeline.rootNode = _view;
    _view.prepareInitialFrame();
    _root = RenderObjectToWidgetAdapter<RenderBox>(
      container: _boundary,
      child: MediaQuery(
        // no animation: nothing here moves one on
        data: MediaQueryData(size: _size, disableAnimations: true),
        child: child,
      ),
    ).attachToRenderTree(_build);
  }

  Size _size;
  final _boundary = RenderRepaintBoundary();
  final _pipeline = PipelineOwner();
  final _build = BuildOwner(focusManager: FocusManager());
  late final RenderObjectToWidgetElement<RenderBox> _root;
  late final _view = RenderView(
    view: WidgetsBinding.instance.platformDispatcher.views.first,
    configuration: _configuration,
    child: _boundary,
  );

  ViewConfiguration get _configuration => ViewConfiguration(
    physicalConstraints: BoxConstraints.tight(_size),
    logicalConstraints: BoxConstraints.tight(_size),
  );

  void _frame() {
    _build
      ..buildScope(_root)
      ..finalizeTree();
    _pipeline
      ..flushLayout()
      ..flushCompositingBits()
      ..flushPaint();
  }

  /// Draws until what the page does by itself (words that load, a surface
  /// that reads its messages) is done.
  Future<void> settle() async {
    for (var i = 0; i < 5; i++) {
      _frame();
      await Future<void>.delayed(const Duration(milliseconds: 20));
    }
    _frame();
  }

  /// Makes it as high as what it scrolls, up to [most].
  Future<void> grow(double most) async {
    var more = 0.0;
    void visit(Element e) {
      if (e case StatefulElement(state: final ScrollableState s)
          when s.position.axis == .vertical) {
        more = math.max(more, s.position.maxScrollExtent);
        return;
      }
      e.visitChildren(visit);
    }

    _root.visitChildren(visit);
    if (more > 0) {
      _size = Size(_size.width, math.min(most, _size.height + more));
      _view.configuration = _configuration;
      await settle();
    }
  }

  Future<Uint8List?> png() async {
    final image = await _boundary.toImage(
      pixelRatio: math.min(2, maxPictureSide / _size.longestSide),
    );
    try {
      final bytes = await image.toByteData(format: ui.ImageByteFormat.png);
      return bytes?.buffer.asUint8List();
    } finally {
      image.dispose();
    }
  }

  void dispose() {
    // an empty tree in its place: the states of this one end
    RenderObjectToWidgetAdapter<RenderBox>(
      container: _boundary,
    ).attachToRenderTree(_build, _root);
    _build
      ..buildScope(_root)
      ..finalizeTree();
    _pipeline.rootNode = null;
    _view.dispose();
    _pipeline.dispose();
    _build.focusManager.dispose();
  }
}
