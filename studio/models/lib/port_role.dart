/// What a port of a block type is for, when the catalog says it (spec 06
/// 0.2.46 `roles`, ADR 0077 §2). A port with no role carries a value.
enum PortRole {
  /// An input that fires: on an event or on a value other than the one
  /// before; never on a start sample, a constant or null.
  trigger('trigger'),

  /// An output that sends an event each time something happened.
  event('event');

  const PortRole(this.wire);

  /// The catalog's name of the role.
  final String wire;

  static PortRole? fromWire(String s) => switch (s) {
    _ when s == trigger.wire => trigger,
    _ when s == event.wire => event,
    _ => null,
  };
}
