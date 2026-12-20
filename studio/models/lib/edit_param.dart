import 'package:freezed_annotation/freezed_annotation.dart';

import 'param_spec.dart';
import 'point_param.dart';

part 'edit_param.freezed.dart';

/// One parameter of a point's `edit`, with the board's name for it (null:
/// one the board does not name).
@freezed
abstract class EditParam with _$EditParam {
  const factory EditParam({required ParamSpec spec, PointParam? param}) =
      _EditParam;
}
