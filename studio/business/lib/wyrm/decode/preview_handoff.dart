import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:material_ui/material_ui.dart' show ThemeMode;
import 'package:models/ca_pin.dart';
import 'package:models/view_project_content.dart';
import 'package:wyrm_client/wyrm_client.dart' show GatewaySession;

import '../session.dart';
import 'decoded.dart';

/// What the main engine hands a preview window (docs/studio.md §7.9) over
/// the window channel: the project to draw, the session to draw it with,
/// the CA pinned for its gateway, and the theme and language on screen.
///
/// It crosses one boundary only, between two engines of the same process,
/// as the plain map of [toWire]; [previewHandoffOf] reads it back. Its
/// [toString] leaves the session out.
final class PreviewHandoff {
  const PreviewHandoff({
    required this.project,
    required this.gateway,
    required this.mode,
    required this.locale,
    this.pin,
    this.window,
  });

  final ViewProjectContent project;
  final GatewayHandoff gateway;
  final CaPin? pin;
  final ThemeMode mode;

  /// `en`, `uk`.
  final String locale;

  /// The native window the preview draws in, as the main engine found it:
  /// the preview has no title bar of its own and moves that window when
  /// its top bar is dragged. Null when it was not found.
  final int? window;

  /// This handoff for the native window [id].
  PreviewHandoff inWindow(int? id) => PreviewHandoff(
    project: project,
    gateway: gateway,
    pin: pin,
    mode: mode,
    locale: locale,
    window: id,
  );

  Map<String, Object?> toWire() => {
    'project': projectWireOf(project),
    'gateway': gateway.base.text,
    'session': gateway.held.session,
    'exp': gateway.held.exp,
    'pin': switch (pin) {
      final p? => {
        'origin': p.origin,
        'ca': p.ca,
        'code': p.code,
        'site': p.site,
        'connectTo': ?p.connectTo,
      },
      null => null,
    },
    'mode': mode.name,
    'locale': locale,
    'window': window,
  };

  @override
  String toString() => 'PreviewHandoff(${project.id}, $gateway)';
}

const _shape = 'preview handoff';

/// The window channel between Studio's main engine and its preview
/// windows. Only the main engine answers it.
const previewChannel = 'wyrm.studio/preview';

/// [p] as it crosses the window channel; [viewProjectContentOf] reads it
/// back.
Map<String, Object?> projectWireOf(ViewProjectContent p) => {
  'id': p.id,
  'title': p.title,
  'manifest': p.manifest,
  'docs': p.docs.unlock,
};

/// [v] as a [ViewProjectContent]: what [projectWireOf] wrote.
Decoded<ViewProjectContent> viewProjectContentOf(Object? v) =>
    switch (_projectOf(v)) {
      final p? => Valid(p),
      null => const Invalid('view project', '', 'not a project'),
    };

/// The project id a preview window asks for ([v], the call's argument).
String? previewProjectOf(Object? v) => v is String && v.isNotEmpty ? v : null;

/// [v] as a [PreviewHandoff]: what [PreviewHandoff.toWire] wrote.
Decoded<PreviewHandoff> previewHandoffOf(Object? v) {
  if (v is! Map<Object?, Object?>) {
    return const Invalid(_shape, '', 'not a map');
  }
  final project = _projectOf(v['project']);
  if (project == null) {
    return const Invalid(_shape, 'project', 'not a project');
  }
  final gateway = switch (v['gateway']) {
    final String text => gatewayOf(text),
    _ => null,
  };
  if (gateway == null) {
    return const Invalid(_shape, 'gateway', 'not a gateway address');
  }
  final session = v['session'];
  if (session is! String || session.isEmpty) {
    return const Invalid(_shape, 'session', 'missing');
  }
  final exp = switch (v['exp']) {
    final int n => n,
    _ => 0,
  };
  final mode = switch (v['mode']) {
    final String name => ThemeMode.values.asNameMap()[name],
    _ => null,
  };
  final locale = v['locale'];
  if (mode == null || locale is! String) {
    return const Invalid(_shape, 'mode', 'not a theme and a language');
  }
  return Valid(
    PreviewHandoff(
      project: project,
      gateway: GatewayHandoff(
        base: gateway,
        held: GatewaySession(session: session, exp: exp),
      ),
      pin: _pinOf(v['pin']),
      mode: mode,
      locale: locale,
      window: switch (v['window']) {
        final int id => id,
        _ => null,
      },
    ),
  );
}

ViewProjectContent? _projectOf(Object? v) => switch (v) {
  {
    'id': final String id,
    'title': final String title,
    'manifest': final String manifest,
    'docs': final Map<Object?, Object?> docs,
  } =>
    ViewProjectContent(
      id: id,
      title: title,
      manifest: manifest,
      docs: {
        for (final MapEntry(:key, :value) in docs.entries)
          if ((key, value) case (final String k, final String text)) k: text,
      }.lock,
    ),
  _ => null,
};

CaPin? _pinOf(Object? v) => switch (v) {
  {
    'origin': final String origin,
    'ca': final String ca,
    'code': final String code,
  } =>
    CaPin(
      origin: origin,
      ca: ca,
      code: code,
      site: switch (v['site']) {
        final String s => s,
        _ => '',
      },
      connectTo: switch (v['connectTo']) {
        final String s => s,
        _ => null,
      },
    ),
  _ => null,
};
