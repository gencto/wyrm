import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';
import 'package:ui/alerts/trust_card.dart';
import 'package:ui/containers/broker_card.dart';
import 'package:ui/containers/discover_panel.dart';
import 'package:ui/models/tone.dart';
import 'package:ui/models/value_changed.dart';
import 'package:ui/pages/log_in_data.dart';
import 'package:ui/pages/log_in_page.dart';

// The data of boards *Discover*, *DiscoverScan*, *DiscoverTrust* and
// *DiscoverNone* (design canvas, docs/design/specs/unlock-discover.md §4),
// as LogInPage arguments.

void _none(Object? _) {}

FieldVm<String?> _field(String? v) => FieldVm(value: v, onChanged: _none);

const _plant = BrokerVm(
  id: 'https://plant.local:8446',
  name: 'plant',
  detail: 'local network · 12 ms',
  tone: Tone.good,
  note: 'Touch ID',
  noteTone: Tone.ember,
);

const _wifi = 'Wi-Fi “Plant-OT”';

List<BrokerVm> _rows() => [
  const BrokerVm(
    id: 'line3',
    name: 'line3',
    detail: '10.0.7.31:8446 · wyrmd 0.9.4',
    tone: Tone.good,
  ),
  BrokerVm(
    id: 'lab',
    name: 'lab',
    detail: 'lab-bench.local:8446 · wyrmd 0.9.2',
    tone: Tone.good,
    note: S.current.tagNew,
    noteTone: Tone.warn,
  ),
  BrokerVm(
    id: 'test-rig',
    name: 'test-rig',
    detail: 'http://10.0.7.88:8080 · ${S.current.problemPlainHttp}',
    tone: Tone.bad,
    enabled: false,
  ),
];

/// The list of brokers with those found on the network, and the check of
/// one picked; [stage] as the board's
/// `stage` prop: `found`, `scan`, `trust`, `none`.
Widget discover(String stage) {
  final trust = stage == 'trust';
  final none = stage == 'none';
  final rows = _rows();
  return LogInPage(
    stage: trust ? LogInStage.way : LogInStage.broker,
    broker: trust
        ? const BrokerVm(
            id: 'https://lab-bench.local:8446',
            name: 'lab',
            detail: 'local network · 9 ms',
            tone: Tone.warn,
          )
        : _plant,
    brokers: [if (!trust && !none) _plant],
    onGateway: _none,
    onChange: () {},
    gateway: _field(trust ? 'https://lab-bench.local:8446' : null),
    gatewayHint: 'https://host:port',
    user: _field('olena'),
    password: _field('correct-horse'),
    isWaiting: false,
    onPressedLogIn: () {},
    standby: _field(null),
    remember: const FieldVm<bool>(value: true, onChanged: _none),
    discover: trust
        ? null
        : DiscoverPanelVm(
            status: switch (stage) {
              'scan' => S.current.discoverLooking('$_wifi (10.0.7.0/24)'),
              'none' => S.current.discoverNothing,
              _ => S.current.discoverFound(3, _wifi),
            },
            scanning: stage == 'scan',
            rows: switch (stage) {
              'scan' => rows.take(1).toList(),
              'none' => const [],
              _ => rows,
            },
            none: none
                ? DiscoverNoneVm(
                    title: S.current.discoverNothing,
                    reasons: [
                      DiscoverReasonVm(S.current.whyMulticast),
                      DiscoverReasonVm(
                        S.current.whyPermissionMac,
                        settings: S.current.openSettings,
                      ),
                      DiscoverReasonVm(
                        S.current.whyAnnounce,
                        tone: Tone.neutral,
                      ),
                      DiscoverReasonVm(S.current.whyType, tone: Tone.good),
                    ],
                    range: _field('10.0.7.0/24'),
                    port: _field('8446'),
                  )
                : null,
          ),
    onOpenSettings: () {},
    trust: trust
        ? TrustCardVm(
            code: const [
              '4F2A',
              '91C0',
              'D7E3',
              '5B18',
              'A0C4',
              '7E29',
              '3D6F',
              'B812',
            ],
            where: S.current.trustWhere('wyrmd ca fingerprint'),
            command: 'wyrmd ca fingerprint',
          )
        : null,
  );
}
