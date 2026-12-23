import 'dart:convert';

import 'package:wyrm_client/wyrm_client.dart' show GatewaySession;

import '../session.dart';
import 'served_project.dart';
import 'viewer_handoff.dart';
import 'viewer_place.dart';

/// What the viewer's page asks of the server that serves it, and of the
/// session it holds. Tests pass a fake.
class ViewerHost {
  const ViewerHost(this.base);

  /// The page's address.
  final Uri base;

  /// The session Studio handed over for [code]; null: used or too old.
  Future<GatewaySession?> takeHandoff(String code) => fetchHandoff(base, code);

  /// The published project [id] for the session [bearer]; null: not served
  /// to it.
  Future<ServedView?> project(String id, {required String bearer}) =>
      fetchServedProject(base, id, bearer: bearer);

  /// The id of the gateway's record of this server; null: a company
  /// sign-in cannot come back to this page.
  Future<String?> server() => fetchViewerServer(base);

  /// Goes on with the session [held], over this page's own server.
  Future<WyrmSession> resume(GatewaySession held) => switch (gatewayOf(
    base.origin,
  )) {
    final gateway? => const GatewayLogin().resume(
      GatewayHandoff(base: gateway, held: held),
    ),
    null => throw const FormatException('the page has no web address'),
  };

  /// The session of [session] as text can carry it, for the tab's keep.
  GatewaySession? heldBy(WyrmSession session) => handoffOf(session)?.held;
}

/// The session of a tab over a reload of its page.
final class KeptViewerSession {
  const KeptViewerSession({required this.held, required this.cut});

  final GatewaySession held;

  /// It is a session for this one project, which Studio opened (ADR
  /// 0078): nobody logs in for it again here.
  final bool cut;

  String get text => jsonEncode({
    'session': held.session,
    'exp': held.exp,
    'cut': cut,
  });

  /// [text] read back; null when it does not read.
  static KeptViewerSession? of(String? text) => switch (heldSessionOf(text)) {
    final held? => KeptViewerSession(
      held: held,
      cut: switch (jsonDecode(text!)) {
        {'cut': true} => true,
        _ => false,
      },
    ),
    null => null,
  };
}

/// A company sign-in that left this page (ADR 0078): what the tab keeps
/// while the browser is at the identity provider. The verifier never goes
/// into an address.
final class ViewerSignIn {
  const ViewerSignIn({
    required this.attempt,
    required this.verifier,
    required this.project,
    required this.site,
    required this.label,
  });

  final String attempt;
  final String verifier;

  /// The project the person was opening.
  final String project;

  /// The gateway's site and the method's name, for what is said of a
  /// sign-in that failed.
  final String site;
  final String label;

  String get text => jsonEncode({
    'attempt': attempt,
    'verifier': verifier,
    'project': project,
    'site': site,
    'label': label,
  });

  /// [text] read back; null when it does not read.
  static ViewerSignIn? of(String? text) {
    if (text == null) {
      return null;
    }
    try {
      return switch (jsonDecode(text)) {
        {
          'attempt': final String attempt,
          'verifier': final String verifier,
          'project': final String project,
          'site': final String site,
          'label': final String label,
        } =>
          ViewerSignIn(
            attempt: attempt,
            verifier: verifier,
            project: project,
            site: site,
            label: label,
          ),
        _ => null,
      };
    } on FormatException {
      return null;
    }
  }
}

/// Where a page of the viewer starts: what its address says, and for the
/// return of a company sign-in what the tab kept.
final class ViewerLanding {
  const ViewerLanding({this.project, this.handoff, this.signIn, this.code});

  /// The landing of [page], with [kept] the tab's sign-in in flight. An
  /// answer whose attempt this tab did not start is dropped: the page
  /// then only asks for a log-in.
  factory ViewerLanding.of(Uri page, {ViewerSignIn? kept}) {
    if (page.path != viewerSsoPath) {
      return ViewerLanding(
        project: viewerProjectOf(page),
        handoff: handoffCodeOf(page),
      );
    }
    final code = page.queryParameters['code'] ?? '';
    final ours =
        kept != null &&
        code.isNotEmpty &&
        page.queryParameters['attempt'] == kept.attempt;
    return ViewerLanding(
      project: kept?.project,
      signIn: ours ? kept : null,
      code: ours ? code : null,
    );
  }

  /// The project to show; null: the address names none.
  final String? project;

  /// The one-time code of Studio's *Open in browser*.
  final String? handoff;

  /// The finished sign-in and its one-time code.
  final ViewerSignIn? signIn;
  final String? code;
}

/// The project id of the page's address: `/viewer/<id>[/...]`; null when
/// the address names none.
String? viewerProjectOf(Uri page) => switch (page.pathSegments) {
  ['viewer', final id, ...] when id.isNotEmpty => id,
  _ => null,
};

/// The path of the page of the project [id].
String viewerProjectPath(String id) => '/viewer/${Uri.encodeComponent(id)}';

/// [url] when a browser may be sent there for a sign-in: a web address,
/// never a script or another scheme; null else.
Uri? signInPageOf(String url) => switch (Uri.tryParse(url)) {
  final u? when (u.isScheme('https') || u.isScheme('http')) && u.hasAuthority =>
    u,
  _ => null,
};
