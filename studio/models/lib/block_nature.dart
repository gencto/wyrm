/// What kind a block type is, as the catalog says it (spec 06 0.2.46
/// `kind`, ADR 0077 §2): a trigger block acts when a trigger port fires, a
/// binding block follows the values bound into it, a mixed one does both.
enum BlockNature {
  trigger('trigger'),
  binding('binding'),
  mixed('mixed');

  const BlockNature(this.wire);

  /// The catalog's name of the kind.
  final String wire;

  static BlockNature? fromWire(String s) => switch (s) {
    _ when s == trigger.wire => trigger,
    _ when s == binding.wire => binding,
    _ when s == mixed.wire => mixed,
    _ => null,
  };
}
