import 'package:freezed_annotation/freezed_annotation.dart';

import 'port_end.dart';

part 'flow_edge.freezed.dart';

/// One edge of a flow: `<from>.<fromPort>` → `<to>.<toPort>`.
@freezed
abstract class FlowEdge with _$FlowEdge {
  const factory FlowEdge({
    required String from,
    required String fromPort,
    required String to,
    required String toPort,

    /// The copy of [from] whose output it reads, when [from] is an
    /// instance made once per item (`each`, spec 06 0.2.47): the edge is
    /// written `<from>/<fromCopy>.<fromPort>`. Null for any other source.
    int? fromCopy,

    /// The copy of [to] whose input alone it feeds (`<to>/<toCopy>.<port>`);
    /// null: the input of the node, or of every copy.
    int? toCopy,
  }) = _FlowEdge;

  const FlowEdge._();

  /// A wire from [from] to [to].
  factory FlowEdge.between(PortEnd from, PortEnd to) => FlowEdge(
    from: from.block,
    fromPort: from.port,
    to: to.block,
    toPort: to.port,
  );

  /// Where it starts: an output.
  PortEnd get source => PortEnd(from, fromPort);

  /// Where it ends: an input.
  PortEnd get target => PortEnd(to, toPort);

  /// Its ends as a definition names them: the node is `<node>/<copy>` for
  /// the port of one copy. A custom block's `to` and `from` hold them so.
  PortEnd get writtenSource => _written(from, fromCopy, fromPort);
  PortEnd get writtenTarget => _written(to, toCopy, toPort);

  /// Its ends as a definition's edge writes them: `<node>.<port>`, or
  /// `<node>/<copy>.<port>` for the port of one copy.
  String get sourceWire => writtenSource.wire;
  String get targetWire => writtenTarget.wire;

  static PortEnd _written(String node, int? copy, String port) =>
      PortEnd(copy == null ? node : '$node/$copy', port);
}
