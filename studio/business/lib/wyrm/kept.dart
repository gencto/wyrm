/// A value kept per object in an [Expando], null too: an [Expando] holds
/// no null, so a value read once as null is kept in this box.
final class Kept<T> {
  const Kept(this.value);

  final T value;
}
