import 'package:freezed_annotation/freezed_annotation.dart';

part 'sys_about.freezed.dart';

/// What System shows of a value node of `sys`: its description
/// (`attr.description`) and its unit (`~meta.unit`), each null when the
/// node has none.
@freezed
abstract class SysAbout with _$SysAbout {
  const factory SysAbout({String? description, String? unit}) = _SysAbout;
}
