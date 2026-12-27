import 'package:async_redux/async_redux.dart';
import 'package:business/redux/app_state.dart';
import 'package:business/redux/login/actions/choose_gateway_action.dart';
import 'package:business/redux/login/actions/log_in_action.dart';
import 'package:business/redux/login/actions/open_log_in_action.dart';
import 'package:business/redux/login/actions/probe_gateway_action.dart';
import 'package:business/redux/login/actions/set_main_gateway_action.dart';
import 'package:business/redux/login/actions/show_gateways_action.dart';
import 'package:business/wyrm/log_in_page.dart';
import 'package:business/wyrm/session.dart';
import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:models/access_token_ask.dart';
import 'package:models/answer_fault.dart';
import 'package:models/log_in_step.dart';
import 'package:models/unlock_stage.dart';

import 'support/fake_wyrm.dart';

/// A broker whose main gateway is silent and whose standby answers.
final class _StandbyOnly extends FakeLogin {
  @override
  Future<GatewayProbe> probe(
    GatewayAddress gateway, {
    Duration timeout = const Duration(seconds: 5),
  }) async => gateway.uri.host == 'plant.local'
      ? const GatewayProbe.noAnswer(AnswerFault.timedOut())
      : const GatewayProbe.answered(7);
}

/// The three steps of the log-in page (docs/design/specs/login.md §3): the
/// broker, the way to it, the ways to log in.
void main() {
  const plant = 'https://plant.local:8446';
  const lab = 'https://lab.local:8446';

  AppState page({String? gateway}) => AppState.initial().copyWith.login(
    gateway: gateway,
    user: 'olena',
    password: 'typed',
    recent: const IListConst([plant, lab]),
  );

  SelectLogin login(Store<AppState> s) => SelectLogin(s.state);

  test('no broker known: the list, each of them asked, the network searched '
      'by itself', () async {
    final fake = FakeLogin();
    final s = fakeStore(login: fake, initial: page());
    await s.dispatchAndWait(OpenLogInAction());

    expect(login(s).pageStep, LogInStep.broker);
    expect({for (final u in fake.probed) '$u'}, {plant, lab});
    expect(
      [for (final b in login(s).brokers) (b.host, b.reach, b.ms)],
      [
        ('plant.local:8446', BrokerReach.answered, 12),
        ('lab.local:8446', BrokerReach.answered, 12),
      ],
    );
    expect(s.state.discovery.open, isTrue);
  });

  test('a broker known: straight to the ways to log in', () async {
    final s = fakeStore(initial: page(gateway: plant));
    expect(login(s).pageStep, LogInStep.way, reason: 'its answer is awaited');
    await s.dispatchAndWait(OpenLogInAction());
    expect(login(s).pageStep, LogInStep.signIn);
    expect(s.state.discovery.open, isFalse);
  });

  test('typing an address does not leave the list; picking does, and the '
      'search closes', () async {
    final s = fakeStore(initial: page());
    await s.dispatchAndWait(OpenLogInAction());
    await s.dispatchAndWait(SetMainGatewayAction(lab));
    expect(login(s).pageStep, LogInStep.broker);

    await s.dispatchAndWait(ChooseGatewayAction());
    expect(login(s).pageStep, LogInStep.signIn);
    expect(login(s).broker.host, 'lab.local:8446');
    expect(s.state.discovery.open, isFalse);
  });

  test('no answer and Cloudflare Access are the way; Try again asks '
      'afresh', () async {
    final fake = FakeLogin(
      answer: const GatewayProbe.noAnswer(AnswerFault.timedOut()),
    );
    final s = fakeStore(
      login: fake,
      initial: page(gateway: plant),
    );
    await s.dispatchAndWait(OpenLogInAction());
    expect(login(s).pageStep, LogInStep.way);
    expect(login(s).noAnswer, isTrue);
    expect(login(s).reason, const AnswerFault.timedOut());

    fake.answer = const GatewayProbe.noAnswer(
      AnswerFault.access(AccessTokenAsk.token),
    );
    final asking = s.dispatchAndWait(ChooseGatewayAction());
    expect(login(s).noAnswer, isFalse, reason: 'the old answer is dropped');
    expect(login(s).pageStep, LogInStep.way);
    await asking;
    expect(login(s).accessBlocks, isTrue);
    expect(login(s).pageStep, LogInStep.way);

    fake.answer = const GatewayProbe.answered(9);
    await s.dispatchAndWait(ChooseGatewayAction());
    expect(login(s).pageStep, LogInStep.signIn);
    expect(s.state.login.password, 'typed', reason: 'the same broker');
  });

  test('a log-in nobody answered goes back to the way', () async {
    final fake = FakeLogin();
    final s = fakeStore(
      login: fake,
      initial: page(gateway: plant),
    );
    await s.dispatchAndWait(OpenLogInAction());
    fake.answer = const GatewayProbe.noAnswer(AnswerFault.refusedAfter(3));
    await s.dispatchAndWait(LogInAction());
    expect(login(s).pageStep, LogInStep.way);
    expect(login(s).reason, const AnswerFault.refusedAfter(3));
  });

  test('the standby answers for a silent main gateway: on to the log-in, '
      'and a key can be tried', () async {
    final s = fakeStore(
      login: _StandbyOnly(),
      initial: page(gateway: '$plant, $lab').copyWith.device(keyId: 'k'),
    );
    await s.dispatchAndWait(ProbeGatewayAction());
    expect(login(s).pageStep, LogInStep.signIn);
    expect(login(s).broker.reach, BrokerReach.answered);
    expect(login(s).broker.ms, 7);
    expect(login(s).keyReady, isTrue);
  });

  test('Change goes to the list and leaves what was of that broker', () async {
    final s = fakeStore(
      initial: page(gateway: plant).copyWith.device(
        stage: UnlockStage.fallback,
      ),
    );
    await s.dispatchAndWait(OpenLogInAction());
    await s.dispatchAndWait(ShowGatewaysAction());
    expect(login(s).pageStep, LogInStep.broker);
    expect(s.state.login.password, isNull);
    expect(s.state.device.stage, UnlockStage.none);
    expect(s.state.login.gateway, isEmpty, reason: 'it is in the list');

    await s.dispatchAndWait(SetMainGatewayAction('https://typo.local'));
    await s.dispatchAndWait(ChooseGatewayAction());
    await s.dispatchAndWait(ShowGatewaysAction());
    expect(
      s.state.login.gateway,
      'https://typo.local',
      reason: 'an address typed stays to be mended',
    );
  });
}
