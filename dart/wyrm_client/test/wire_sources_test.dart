// The closed sets of the gateway and the agent link equal their source of
// truth on the Rust side: the literals are read from the Rust files (and
// ADR 0050 for `role`) and compared both ways. Each extraction must find
// something: a Rust refactor that moves a list fails here instead of
// passing with nothing compared.

import 'dart:io';

import 'package:test/test.dart';
import 'package:wyrm_client/wyrm_client.dart';

final _repo = Directory.current.parent.parent.path;

String _src(String path) => File('$_repo/$path').readAsStringSync();

/// The text from [start] to the first [end] after it, both included.
String _block(String text, String start, String end, {String? what}) {
  final i = text.indexOf(start);
  if (i < 0) fail('${what ?? start}: not found');
  final j = text.indexOf(end, i + start.length);
  if (j < 0) fail('${what ?? start}: no end');
  return text.substring(i, j + end.length);
}

/// Every `"<literal>"` in [text] matched by [re] (group 1).
Set<String> _all(String text, RegExp re, String what) {
  final out = {for (final m in re.allMatches(text)) m.group(1)!};
  if (out.isEmpty) fail('$what: nothing extracted');
  return out;
}

/// The `=> "name"` arms of `fn name(self)` in `impl <ty> {`.
Set<String> _names(String text, String ty) {
  final impl = _block(text, 'impl $ty {', '\n}\n', what: 'impl $ty');
  final f = _block(impl, 'fn name(self)', '\n    }\n', what: '$ty::name');
  return _all(f, RegExp(r'=> "([a-z0-9_]+)"'), '$ty::name');
}

/// The `=> "name"` arms of a `wyrm_core::name_enum!` set `enum <ty> as "…" {`.
Set<String> _nameEnum(String text, String ty) {
  final e = _block(text, 'enum $ty as ', '\n    }\n', what: 'name_enum! $ty');
  return _all(e, RegExp(r'=> "([a-z0-9_~]+)"'), 'name_enum! $ty');
}

Set<String> _wires(List<WireName> values) => {for (final v in values) v.wire};

void main() {
  group('crates/wyrm-gateway', () {
    final devices = _src('crates/wyrm-gateway/src/devices.rs');
    final http = _src('crates/wyrm-gateway/src/http.rs');
    final ws = _src('crates/wyrm-gateway/src/ws.rs');

    test('DevicePlatform = name_enum! Platform', () {
      expect(_wires(DevicePlatform.values), _nameEnum(devices, 'Platform'));
    });

    test('DeviceAlg = name_enum! KeyAlg', () {
      expect(_wires(DeviceAlg.values), _nameEnum(devices, 'KeyAlg'));
    });

    test('StepUp = StepUp::name', () {
      expect(_wires(StepUp.values), _names(devices, 'StepUp'));
    });

    test('GatewayDeviceState = the states of devices_of', () {
      final f = _block(devices, 'let state = if', '};');
      expect(
        _wires(GatewayDeviceState.values),
        _all(f, RegExp(r'"([a-z_]+)"'), 'device states'),
      );
    });

    test('GatewayRefusal = the codes of From<Refused>', () {
      final f = _block(http, 'impl From<Refused> for ApiError', '\n}\n');
      final codes = {
        ..._all(f, RegExp(r'"([a-z_]+)" =>'), 'Refused::Code arms'),
        ..._all(f, RegExp(r'coded\("([a-z_]+)"'), 'coded(...)'),
      };
      expect(_wires(GatewayRefusal.values), codes);
    });

    test('GatewayRole = ADR 0050 role', () {
      final adr = _src('docs/adr/0050-device-unlock-and-gateway-discovery.md');
      final row = RegExp(r'\| `role` \| `(\w+)` or `(\w+)`').firstMatch(adr);
      expect(row, isNotNull, reason: 'the role row of ADR 0050 moved');
      expect(_wires(GatewayRole.values), {row!.group(1), row.group(2)});
      final info = _block(
        _src('crates/wyrm-gateway/src/lib.rs'),
        'pub fn info(&self)',
        '\n    }\n',
      );
      expect(
        GatewayRole.fromWire(
          RegExp(r'"role"\.to_owned\(\), Value::from\("(\w+)"\)')
                  .firstMatch(info)
                  ?.group(1) ??
              '',
        ),
        isNotNull,
      );
    });

    test('FrameOp = the ops ws.rs serves', () {
      final op = _src('crates/wyrm-gateway/src/ws/op.rs');
      expect(_wires(FrameOp.values), _nameEnum(op, 'OpName'));
    });

    test('FrameEventKind = the event types ws.rs sends', () {
      expect(
        _wires(FrameEventKind.values),
        _all(ws, RegExp(r'event_frame\(\s*id,\s*"([a-z_]+)"'), 'event_frame'),
      );
    });
  });

  group('crates/wyrm-gateway signin (ADR 0060)', () {
    final store = _src('crates/wyrm-gateway/src/signin/store.rs');
    final signin = _src('crates/wyrm-gateway/src/signin.rs');
    final api = _src('crates/wyrm-gateway/src/signin/api.rs');
    final http = _src('crates/wyrm-gateway/src/http.rs');

    test('LocalMode, SignInKind, SignInIcon, LdapTls = their name_enum!', () {
      expect(_wires(LocalMode.values), _nameEnum(store, 'LocalMode'));
      expect(_wires(SignInKind.values), _nameEnum(store, 'MethodKind'));
      expect(_wires(SignInIcon.values), _nameEnum(store, 'Icon'));
      expect(_wires(LdapTls.values), _nameEnum(store, 'LdapTls'));
    });

    test('LdapGroupsBy = name_enum! GroupsBy', () {
      final e = _block(store, 'enum GroupsBy as ', '\n    }\n');
      expect(
        _wires(LdapGroupsBy.values),
        _all(e, RegExp(r'=> "([A-Za-z]+)"'), 'GroupsBy'),
      );
    });

    test('the attribute sets = their name_enum! (ADR 0061)', () {
      final attrs = _src('crates/wyrm-gateway/src/signin/attrs.rs');
      final people = _src('crates/wyrm-gateway/src/signin/people.rs');
      expect(_wires(AttrType.values), _nameEnum(attrs, 'AttrType'));
      expect(_wires(AttrTransform.values), _nameEnum(attrs, 'AttrTransform'));
      expect(_wires(AttrSource.values), _nameEnum(attrs, 'AttrSource'));
      expect(_wires(AttrProblem.values), _nameEnum(attrs, 'Problem'));
      expect(_wires(AttrState.values), _nameEnum(people, 'AttrState'));
    });

    test('SignInStepState = name_enum! StepState', () {
      expect(_wires(SignInStepState.values), _nameEnum(signin, 'StepState'));
    });

    test('SignInStepKind = the steps the tests report', () {
      final steps = <String>{};
      for (final f in ['ldap.rs', 'oidc.rs', 'api.rs']) {
        final text = _src('crates/wyrm-gateway/src/signin/$f');
        steps.addAll([
          for (final m in RegExp(
            r'(?:\bstep\(|no_secret\(|step: )"([a-z_]+)"',
          ).allMatches(text))
            m.group(1)!,
        ]);
      }
      expect(_wires(SignInStepKind.values), steps);
    });

    test('AccessRequestState, AccessAskState = the states of api.rs', () {
      final r = _block(api, 'fn request_value', '};');
      expect(
        _wires(AccessRequestState.values),
        _all(r, RegExp(r'=> "([a-z]+)"'), 'request states'),
      );
      final mine = _block(api, 'let state = match &req', '};');
      expect(
        _wires(AccessAskState.values),
        _all(mine, RegExp(r'=> "([a-z]+)"'), 'ask states'),
      );
    });

    test('SsoPurpose = the purposes of start', () {
      final f = _block(api, 'let purpose = match purpose.as_deref()', '};');
      expect(
        _wires(SsoPurpose.values),
        _all(f, RegExp(r'Some\("([a-z]+)"\)'), 'purposes'),
      );
    });

    test('SignInRefusal = the codes of From<LoginError>, and no_role', () {
      final f = _block(http, 'impl From<LoginError> for ApiError', '\n}\n');
      final role = _block(http, 'pub(crate) fn has_role', '\n}\n');
      final coded = RegExp(
        r'coded\(\s*StatusCode::\w+,\s*Status::\w+,\s*"([a-z_]+)"',
      );
      expect(_wires(SignInRefusal.values), {
        ..._all(f, coded, 'LoginError codes'),
        ..._all(role, coded, 'has_role code'),
      });
    });
  });

  group('links/agent', () {
    final lib = _src('links/agent/src/lib.rs');
    final tools = _src('links/agent/src/tools.rs');

    test('AgentTaskState = wire_enum! TaskState (codes and names)', () {
      final e = _block(lib, 'pub enum TaskState {', '\n    }');
      final rust = {
        for (final m in RegExp(r'(\d+) => "([a-z_]+)"').allMatches(e))
          '${m.group(1)}=${m.group(2)}',
      };
      expect(rust, isNotEmpty);
      expect({
        for (final s in AgentTaskState.values) '${s.code}=${s.wire}',
      }, rust);
    });

    test('AgentEventKind = the events of progress()', () {
      expect(
        _wires(AgentEventKind.values),
        _all(
          lib,
          RegExp(r'progress\(\s*sink,\s*id,\s*"([a-z_]+)"'),
          'progress',
        ),
      );
    });

    test('AgentStepStatus = StepStatus::name', () {
      expect(_wires(AgentStepStatus.values), _nameEnum(tools, 'StepStatus'));
    });

    test('AgentStepCheck = Check::name', () {
      expect(_wires(AgentStepCheck.values), _names(tools, 'Check'));
    });

    test('AgentFindingRefusal = Refused::name', () {
      expect(_wires(AgentFindingRefusal.values), _nameEnum(tools, 'Refused'));
    });

    test('AgentStepKind = the keys of run_format', () {
      final f = _block(tools, 'fn run_format(&self)', '\n    }\n');
      expect(
        _wires(AgentStepKind.values),
        _all(
          f,
          RegExp(r'OpKind::\w+ => \{\s*m\.insert\(\s*"([a-z_]+)"'),
          'run_format',
        ),
      );
    });

    test('AgentProposalKind = name_enum! ProposalKind', () {
      expect(
        _wires(AgentProposalKind.values),
        _nameEnum(_src('links/agent/src/flow.rs'), 'ProposalKind'),
      );
    });

    test('planUnhashed = name_enum! Unhashed', () {
      expect(planUnhashed, _nameEnum(tools, 'Unhashed'));
    });
  });
}
