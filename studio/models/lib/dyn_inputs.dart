import 'package:freezed_annotation/freezed_annotation.dart';

part 'dyn_inputs.freezed.dart';

/// A family of input ports a parameter adds (spec 06 `dyn_inputs`,
/// `dyn_inputs_more`): one port `<prefix><name>` per name of a list, per
/// key of a map ([keys]) or per number of an entry ([index]).
@freezed
abstract class DynInputs with _$DynInputs {
  const factory DynInputs({
    required String param,
    @Default('') String prefix,

    /// The parameter is a map and its keys name the ports (`args` →
    /// `arg.<name>`, `cells` → `cell.<column>`).
    @Default(false) bool keys,

    /// The parameter is a list and its entries' numbers name the ports
    /// (`conditions` → `value.<n>`, a group's entries counted in place).
    @Default(false) bool index,
  }) = _DynInputs;
}
