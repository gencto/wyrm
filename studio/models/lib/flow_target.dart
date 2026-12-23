import 'package:freezed_annotation/freezed_annotation.dart';
import 'package:wyrm_core/wyrm_core.dart' show Perm;

part 'flow_target.freezed.dart';

/// One command target of a flow: the request key it writes or invokes
/// (`<node>/~set`, `<node>/~act/<action>`) and the level a person proves
/// for it when the flow is deployed (ADR 0008).
@freezed
abstract class FlowTarget with _$FlowTarget {
  const factory FlowTarget({required String key, required Perm level}) =
      _FlowTarget;
}
