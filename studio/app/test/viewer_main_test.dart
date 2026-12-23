// The viewer of published views as a page (ADR 0057, ADR 0078): the
// session it carries on, its end, and a company sign-in that comes back.
import 'dart:convert';

import 'package:app/common/viewer_keep.dart';
import 'package:app/viewer_main.dart';
import 'package:async_redux/async_redux.dart';
import 'package:business/wyrm/session.dart';
import 'package:business/wyrm/sso.dart';
import 'package:business/wyrm/views/new_view_project.dart';
import 'package:business/wyrm/views/served_project.dart';
import 'package:business/wyrm/views/viewer_handoff.dart';
import 'package:business/wyrm/views/viewer_host.dart';
import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:models/view_project_content.dart';
import 'package:ui/pages/viewer_log_in_page.dart';
import 'package:wyrm_client/wyrm_client.dart';

import '../../business/test/support/fake_wyrm.dart';

const _held = GatewaySession(session: 's-1', exp: 1800000000);

/// The page's server and the session it goes on with, without a network.
class _Host extends ViewerHost {
  _Host(this.session, {Uri? page, this.serverId})
    : super(page ?? Uri.parse('https://views.example:8480/viewer/boiler'));

  final FakeSession session;
  final String? serverId;

  /// What going on with a kept session throws.
  Object? resumeFails;
  final resumed = <String>[];
  final asked = <String>[];
  var opensProject = true;

  @override
  Future<GatewaySession?> takeHandoff(String code) async => _held;

  @override
  Future<WyrmSession> resume(GatewaySession held) async {
    resumed.add(held.session);
    if (resumeFails case final e?) {
      // ignore: only_throw_errors, the test's own exception, as given.
      throw e;
    }
    return session;
  }

  @override
  GatewaySession? heldBy(WyrmSession session) => _held;

  @override
  Future<String?> server() async => serverId;

  @override
  Future<ServedView?> project(String id, {required String bearer}) async {
    asked.add('$id $bearer');
    return opensProject
        ? ServedView(
            project: ViewProjectContent(
              id: id,
              title: 'Boiler',
              manifest: '$id.project.json',
              docs: emptyViewProject(id: id, title: 'Boiler').lock,
            ),
            writes: true,
          )
        : null;
  }
}

/// A session cut to [project], as `/api/me` tells it.
FakeSession _cutTo(String project, {bool write = true}) => FakeSession(
  who:
      identityOf(
        subject: 'user:ann',
        site: 'central',
        roles: const [],
        max: 'write',
      ).copyWith(
        admin: false,
        viewer: ViewerScope(project: project, write: write),
      ),
);

void main() {
  tearDown(() {
    for (final slot in ViewerKeepSlot.values) {
      writeViewerKeep(slot, null);
    }
  });

  test("the project id is the segment after /viewer of the page's address", () {
    String? of(String path) => viewerProjectOf(Uri.parse('http://h:1$path'));
    expect(of('/viewer/boiler'), 'boiler');
    expect(of('/viewer/boiler/page2'), 'boiler');
    expect(of('/viewer/'), isNull);
    expect(of('/viewer'), isNull);
    expect(of('/other/boiler'), isNull);
  });

  test("the viewer's own paths are no project's name", () {
    expect(newViewProjectId('SSO', {}), 'sso-2');
    expect(newViewProjectId('Api', {'api-2'}), 'api-3');
  });

  test("the viewer speaks the browser's language when Studio has it", () {
    expect(viewerLocaleOf('uk', ['en', 'uk']), 'uk');
    expect(viewerLocaleOf('de', ['en', 'uk']), 'en');
  });

  test('the session kept over a reload reads back; anything else does not', () {
    expect(heldSessionOf(heldSessionText(_held)), _held);
    expect(heldSessionOf(null), isNull);
    expect(heldSessionOf('not json'), isNull);
    expect(heldSessionOf('{"session":"","exp":1}'), isNull);
    expect(heldSessionOf('{"session":5}'), isNull);
    const kept = KeptViewerSession(held: _held, cut: true);
    expect(KeptViewerSession.of(kept.text)?.held, _held);
    expect(KeptViewerSession.of(kept.text)?.cut, isTrue);
    expect(KeptViewerSession.of(heldSessionText(_held))?.cut, isFalse);
  });

  group('the return of a company sign-in', () {
    const kept = ViewerSignIn(
      attempt: 'a1',
      verifier: 'v',
      project: 'boiler',
      site: 'central',
      label: 'Company',
    );
    ViewerLanding of(String query, {ViewerSignIn? kept}) => ViewerLanding.of(
      Uri.parse('https://h:1/viewer/sso?$query'),
      kept: ViewerSignIn.of(kept?.text),
    );

    test('is taken for the attempt this tab started', () {
      final landing = of('attempt=a1&code=c', kept: kept);
      expect(landing.project, 'boiler');
      expect(landing.signIn?.verifier, 'v');
      expect(landing.code, 'c');
    });

    test('is dropped for another attempt, without a code, or in a tab that '
        'started none', () {
      for (final q in ['attempt=a2&code=c', 'code=c', 'attempt=a1']) {
        final landing = of(q, kept: kept);
        expect(landing.project, 'boiler', reason: q);
        expect(landing.signIn, isNull, reason: q);
        expect(landing.code, isNull, reason: q);
      }
      expect(of('attempt=a1&code=c').project, isNull);
    });

    test('only a web address is a page to sign in on', () {
      expect(signInPageOf('https://idp.example/a?b'), isNotNull);
      expect(signInPageOf('javascript:alert(1)'), isNull);
      expect(signInPageOf('data:text/html,x'), isNull);
      expect(signInPageOf('/viewer/boiler'), isNull);
    });
  });

  group('the page', () {
    late FakeLogin login;
    late List<Uri> left;

    setUp(() {
      login = FakeLogin()
        ..info_ = const GatewayInfo(
          site: 'central',
          version: '0.5.0',
          tls: true,
          features: GatewayFeatures(viewers: true, viewerSession: true),
          signIn: [
            SignInOption(id: 'corp', kind: SourceKind.oidc, label: 'Company'),
            SignInOption(id: 'dir', kind: SourceKind.ldap, label: 'Directory'),
          ],
        );
      left = [];
    });

    Future<void> show(
      WidgetTester tester,
      _Host host, {
      ViewerLanding landing = const ViewerLanding(project: 'boiler'),
    }) async {
      final store = fakeStore(login: login);
      await tester.pumpWidget(
        StoreProvider(
          store: store,
          child: ViewerApp(
            store: store,
            host: host,
            landing: landing,
            login: login,
            newPkce: () => SsoPkce.of('verifier'),
            leave: left.add,
          ),
        ),
      );
      for (var i = 0; i < 10; i++) {
        await tester.pump(const Duration(milliseconds: 20));
      }
    }

    void keep({required bool cut}) => writeViewerKeep(
      .session,
      KeptViewerSession(held: _held, cut: cut).text,
    );

    WyrmException refused() =>
        WyrmException.of(Status.permissionDenied, 'no session');

    testWidgets("the end of Studio's session says to open the view from "
        'Studio again', (tester) async {
      final host = _Host(_cutTo('boiler'));
      await show(
        tester,
        host,
        landing: const ViewerLanding(project: 'boiler', handoff: 'c'),
      );
      expect(host.asked, ['boiler s-1']);
      expect(KeptViewerSession.of(readViewerKeep(.session))?.cut, isTrue);
      expect(find.byType(ViewerLogInPage), findsNothing);

      host.session.gone.complete();
      await tester.pump();
      await tester.pump();
      expect(find.byType(ViewerSessionEnded), findsOneWidget);
      expect(readViewerKeep(.session), isNull);
      await tester.tap(find.text('Log in'));
      await tester.pump();
      expect(find.byType(ViewerLogInPage), findsOneWidget);
    });

    testWidgets('a reload with a session that ended meanwhile says the same; '
        'one that logged in here asks for the log-in', (tester) async {
      keep(cut: true);
      await show(tester, _Host(_cutTo('boiler'))..resumeFails = refused());
      expect(find.byType(ViewerSessionEnded), findsOneWidget);
      expect(readViewerKeep(.session), isNull);
    });

    testWidgets('a kept log-in that ended asks for the log-in', (tester) async {
      keep(cut: false);
      await show(tester, _Host(FakeSession())..resumeFails = refused());
      expect(find.byType(ViewerLogInPage), findsOneWidget);
    });

    testWidgets('a session of another project shows nothing', (tester) async {
      keep(cut: true);
      final host = _Host(_cutTo('other'));
      await show(tester, host);
      expect(find.byType(ViewerNotAvailable), findsOneWidget);
      expect(host.asked, isEmpty);
    });

    testWidgets('a company sign-in leaves for the provider with the record '
        'its own server named, and the tab keeps the verifier', (tester) async {
      await show(tester, _Host(FakeSession(), serverId: 'ab12'));
      expect(find.text('Continue with Company'), findsOneWidget);
      expect(find.text('Continue with Directory'), findsNothing);
      await tester.tap(find.text('Continue with Company'));
      await tester.pump();
      await tester.pump();
      expect('${login.ssoStarted?.returnTo}', 'viewer:ab12');
      expect(login.ssoViewerName, 'views.example');
      expect('${left.single}', isNot(contains('verifier')));
      final kept = jsonDecode(readViewerKeep(.signIn)!) as Map;
      expect(kept['attempt'], 'a1');
      expect(kept['verifier'], 'verifier');
      expect(kept['project'], 'boiler');
    });

    testWidgets('no company sign-in where none can come back', (tester) async {
      await show(tester, _Host(FakeSession()));
      expect(find.byType(ViewerLogInPage), findsOneWidget);
      expect(find.text('Continue with Company'), findsNothing);
    });

    testWidgets('back from the provider the code is exchanged and the project '
        'shows', (tester) async {
      final session = FakeSession();
      login = FakeLogin(session: session)..info_ = login.info_;
      const signIn = ViewerSignIn(
        attempt: 'a1',
        verifier: 'v',
        project: 'boiler',
        site: 'central',
        label: 'Company',
      );
      writeViewerKeep(.signIn, signIn.text);
      final host = _Host(session);
      await show(
        tester,
        host,
        landing: const ViewerLanding(
          project: 'boiler',
          signIn: signIn,
          code: 'c9',
        ),
      );
      expect(login.ssoOpened, (attempt: 'a1', code: 'c9', verifier: 'v'));
      expect(readViewerKeep(.signIn), isNull);
      expect(host.asked, ['boiler s-1']);
      expect(KeptViewerSession.of(readViewerKeep(.session))?.cut, isFalse);
    });

    testWidgets('a sign-in the provider cancelled is said', (tester) async {
      login.ssoOpenFails = FakeViewers.refusedAs('sso_cancelled');
      await show(
        tester,
        _Host(FakeSession()),
        landing: const ViewerLanding(
          project: 'boiler',
          signIn: ViewerSignIn(
            attempt: 'a1',
            verifier: 'v',
            project: 'boiler',
            site: 'central',
            label: 'Company',
          ),
          code: 'c9',
        ),
      );
      expect(find.textContaining('was cancelled'), findsOneWidget);
    });
  });
}
