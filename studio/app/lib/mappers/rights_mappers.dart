import 'package:business/wyrm/rights.dart';
import 'package:models/apply_refusal.dart';
import 'package:models/call_refusal.dart';
import 'package:ui/indicators/level_badge.dart';
import 'package:ui/models/broker_said.dart';
import 'package:ui/models/disabled.dart';
import 'package:ui/overlays/review_panel.dart';
import 'package:wyrm_client/wyrm_client.dart' show Perm;

/// A level of the spec as `ui` words it.
extension PermAccess on Perm {
  AccessLevel get access => switch (this) {
    Perm.none => .none,
    Perm.list => .list,
    Perm.read => .read,
    Perm.write => .write,
    Perm.config => .config,
  };
}

/// What the user lacks, as `ui` says it.
extension LackDisabled on Lack {
  /// The level and the key below the site.
  NeedsLevel get needs => NeedsLevel(level.access, path);

  /// As the reason a control is disabled.
  Disabled get disabled => needs;
}

extension CallRefusalSaid on CallRefusal {
  /// A call the broker refused (an apply, a list the user may not read),
  /// as the screen writes it.
  BrokerSaidVm get said =>
      BrokerSaidVm(status: status.name, message: message, key: key);
}

extension ApplyRefusalShown on ApplyRefusal {
  /// Why an apply stopped, as the review drawer writes it. An action that
  /// said no is named by its title ([titleOf] of its key and its name) and
  /// shown in its own words: it has no status.
  ReviewRefusalVm shown(String Function(String key, String action) titleOf) =>
      switch (this) {
        ApplyRefusalRefused(:final refusal) => .broker(refusal.said),
        ApplyRefusalSaid(:final key, :final action, :final message) => .action(
          titleOf(key, action),
          BrokerSaidVm(message: message, key: key),
        ),
      };
}
