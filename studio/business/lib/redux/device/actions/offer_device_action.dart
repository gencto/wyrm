import 'package:models/unlock_refusal.dart';
import 'package:models/unlock_stage.dart';

import '../../../wyrm/device_keys.dart';
import '../../app_state.dart';
import '../../common/action.dart';
import '../models/device_state.dart';
import 'enable_device_action.dart';

/// What comes after a password login and before Welcome (ADR 0050,
/// unlock-discover.md §2):
///
/// 1. A key that stopped working here (`stale`) has its gateway record
///    removed now (`DELETE /api/devices/<id>`; a failure is ignored, the
///    record cannot log in anyway).
/// 2. After `changed` or `signedOut` with `Turn <name> on again` ticked, the
///    new key is made at once (`EnableDeviceAction`, its prompt in the
///    words of `deps.prompts`) and no offer is shown; `password_due` needs
///    no new key.
/// 3. Else the offer (`device.stage` = `offer`) once per gateway, user and
///    computer: devices on at the gateway, a strong biometric here, Remember
///    on, no key yet, never `Don't ask on this computer`.
/// 4. With no biometric here, the offer's own form says so once per
///    computer (board `UnlockOffer` on Linux) unless the log-in page did.
///
/// Returns with `device.stage` = `offer` when the page must wait for the
/// person, else `none`.
class OfferDeviceAction extends Action {
  @override
  Future<AppState?> reduce() async {
    final account = accountOf(login.gateway, login.user);
    final session = deps.session;
    if (account == null || session == null) {
      return state.copyWith.device(stage: UnlockStage.none);
    }
    final records = deps.deviceRecords;
    var record = await records.read(account.origin, account.user);
    if (record.stale) {
      if (record.deviceId case final id?) {
        try {
          await session.removeDevice(id);
        } on Object {
          // Gone already, or the gateway refuses: it cannot log in anyway.
        }
      }
      record = record.copyWith(
        deviceId: () => null,
        alias: () => null,
        stale: false,
      );
      await records.write(account.origin, account.user, record);
    }
    // How this login signed in (`session.lastKind`, ADR 0060): the
    // *Welcome back* card names it.
    final method = state.session.lastKind[account.origin] ?? '';
    if (record.usable &&
        ((site.role ?? '').isNotEmpty || method != record.method)) {
      record = record.copyWith(role: site.role, method: method);
      await records.write(account.origin, account.user, record);
    }
    final d = state.device;
    // The policy of the gateway just logged in to: the page may have read
    // another gateway's before the field changed.
    final info = await deps.login.info(account.gateway);
    final policy = info == null ? d.policy : info.devices;
    final on = policy?.enabled ?? false;
    final back =
        (d.stage == UnlockStage.changed || d.stage == UnlockStage.signedOut) &&
        d.reEnable &&
        d.refusal != UnlockRefusal.devicesOff &&
        d.refusal != UnlockRefusal.passwordDue;
    // Everything of the user just logged in, who may not be the one the
    // page read when it opened (`Another account or gateway`).
    final base = d.copyWith(
      policy: policy,
      keyId: record.alias,
      deviceId: record.deviceId,
      added: record.added,
      lastUsed: record.lastUsed,
      keySite: info?.site ?? site.name ?? d.keySite,
      keyRole: site.role ?? (record.role.isEmpty ? null : record.role),
      keyMethod: record.method.isEmpty ? null : record.method,
      lockAfter: record.lockAfter,
      dontAsk: record.dontAsk,
      offered: record.offered,
      stale: false,
      refusal: null,
      fallback: null,
    );
    deps.idleLock.arm(Duration(minutes: record.lockAfter));
    if (back && on && d.available && !record.usable) {
      dispatchSync(_Device(base.copyWith(stage: UnlockStage.none)));
      await dispatchAndWait(EnableDeviceAction());
      return null;
    }
    if (on &&
        d.available &&
        !record.usable &&
        !record.dontAsk &&
        !record.offered &&
        login.remember) {
      await records.write(
        account.origin,
        account.user,
        record.copyWith(offered: true),
      );
      return state.copyWith(
        device: base.copyWith(stage: UnlockStage.offer, offered: true),
      );
    }
    if (on && !d.available && !d.noticed && login.remember) {
      await records.markNoticed();
      return state.copyWith(
        device: base.copyWith(stage: UnlockStage.offer, noticed: true),
      );
    }
    return state.copyWith(device: base.copyWith(stage: UnlockStage.none));
  }
}

class _Device extends Action {
  _Device(this.next);

  final DeviceState next;

  @override
  AppState reduce() => state.copyWith(device: next);
}
