import 'package:material_ui/material_ui.dart';
import 'package:ui/alerts/access_token_card.dart';
import 'package:ui/alerts/unreachable_alert.dart';
import 'package:ui/containers/broker_card.dart';
import 'package:ui/containers/welcome_panel.dart';
import 'package:ui/models/tone.dart';
import 'package:ui/models/value_changed.dart';
import 'package:ui/pages/log_in_data.dart';
import 'package:ui/pages/log_in_page.dart';

// The data of the log-in page's three steps (docs/design/specs/login.md §3)
// and of its welcome, as LogInPage arguments.

void _none(Object? _) {}

FieldVm<String?> _field(String? v) => FieldVm(value: v, onChanged: _none);

const _steps = [
  'Reaching plant',
  'Checking user and password',
  'Reading your role and sites',
];

const _plant = BrokerVm(
  id: 'https://plant.local:8446, https://edge.local:8444',
  name: 'plant',
  detail: 'plant.local:8446 + standby · answered in 12 ms',
  tone: Tone.good,
  current: true,
);

const _brokers = <BrokerVm>[
  _plant,
  BrokerVm(
    id: 'https://central.example',
    name: 'central',
    detail: 'central.example:443 · behind Cloudflare Access',
    tone: Tone.warn,
  ),
  BrokerVm(
    id: 'https://line3.local:8446',
    name: 'line3',
    detail: 'line3.local:8446 · no answer',
    tone: Tone.bad,
  ),
];

const _central = BrokerVm(
  id: 'https://central.example',
  name: 'central',
  detail: 'central.example:443 · behind Cloudflare Access',
  tone: Tone.warn,
);

const _down = BrokerVm(
  id: 'https://plant.local:8446, https://edge.local:8444',
  name: 'plant',
  detail: 'plant.local:8446 + standby · no answer',
  tone: Tone.bad,
);

const _asked = BrokerVm(
  id: 'https://plant.local:8446',
  name: 'plant',
  detail: 'plant.local:8446 · checking…',
);

/// One state of the log-in page: `broker`, `checking`, `access`,
/// `unreachable`, `idle`, `signing`, `wrong`, `welcome`.
Widget login({
  String stage = 'idle',
  bool remember = true,
  bool? busy,
  String gateway = 'https://plant.local:8446',
  List<BrokerVm> brokers = _brokers,
  ValueChanged<String?> onGateway = _none,
  VoidCallback? onChange,
}) {
  final unreachable = stage == 'unreachable';
  final wrong = stage == 'wrong';
  return LogInPage(
    stage: switch (stage) {
      'broker' => LogInStage.broker,
      'checking' || 'access' || 'unreachable' => LogInStage.way,
      _ => LogInStage.signIn,
    },
    broker: switch (stage) {
      'checking' => _asked,
      'access' => _central,
      'unreachable' => _down,
      _ => _plant,
    },
    brokers: brokers,
    onGateway: onGateway,
    onChange: onChange ?? () {},
    access: stage == 'access'
        ? const AccessTokenCardVm(host: 'central.example', blocks: true)
        : null,
    gateway: _field(gateway),
    user: _field('olena'),
    password: FieldVm(
      value: 'correct-horse',
      onChanged: _none,
      error: wrong
          ? 'User or password is wrong. Ask an administrator to reset it; '
                'the gateway never sends it by mail.'
          : null,
    ),
    isWaiting: busy ?? stage == 'signing',
    onPressedLogIn: () {},
    version: 'Studio 1.0 · English',
    standby: _field(null),
    remember: FieldVm(value: remember, onChanged: _none),
    steps: _steps,
    step: 1,
    wrong: wrong,
    unreachable: unreachable
        ? const UnreachableAlertVm(
            detail: 'https://plant.local:8446 · connection refused after 5 s',
            advice:
                'The broker may be restarting or this computer is on another '
                'network.',
            standby: 'edge.local:8444',
          )
        : null,
    onUseStandby: () {},
    tls: stage == 'access'
        ? 'TLS · certificate of the central CA'
        : 'TLS · certificate of the plant CA',
    welcome: stage == 'welcome'
        ? const WelcomePanelVm(
            title: 'Welcome, olena',
            site: 'plant',
            facts: [
              'engineer on plant · reaches edge and central',
              '14 links · 2 flows · 1 waiting in quarantine',
            ],
            // The preload at its third step (owner decision 2026-11-08,
            // docs/design/specs/login.md §5): the board has no step list.
            steps: [
              'Reading the tree of plant',
              'Reading the flows',
              'Reading the flow blocks',
              'Reading the links',
              'Reading the sites',
            ],
            step: 2,
          )
        : null,
  );
}

/// Five gateways on one computer (the demo's ports), labelled by
/// `gatewayLabel` (docs/design/specs/login.md §3.1 "Gateway labels"): the
/// one used now does not answer.
const oneHostLabels = [
  '127.0.0.1:8444',
  '127.0.0.1:8445',
  '127.0.0.1:8446',
  '127.0.0.1:18448',
  '127.0.0.1:18449',
];

Widget loginOneHost() => login(
  stage: 'broker',
  gateway: 'http://127.0.0.1:8446',
  brokers: [
    for (final l in oneHostLabels)
      BrokerVm(
        id: 'http://$l',
        name: l,
        detail: l.endsWith(':8446') ? 'no answer' : 'answered in 3 ms',
        tone: l.endsWith(':8446') ? Tone.bad : Tone.good,
        current: l.endsWith(':8446'),
      ),
  ],
);
