// GENERATED CODE - DO NOT MODIFY BY HAND
// coverage:ignore-file
// ignore_for_file: type=lint, type=warning, deprecated_member_use, deprecated_member_use_from_same_package
// ignore_for_file: unused_element, deprecated_member_use, deprecated_member_use_from_same_package, use_function_type_syntax_for_parameters, unnecessary_const, avoid_init_to_null, invalid_override_different_default_values_named, prefer_expression_function_bodies, annotate_overrides, invalid_annotation_target, unnecessary_question_mark

part of 'draft_applied.dart';

// **************************************************************************
// FreezedGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// dart format off
T _$identity<T>(T value) => value;
/// @nodoc
mixin _$DraftApplied {

 String get project;/// The file name of the project's manifest.
 String get manifest;/// The SHA-256 of every text it wrote, by file name.
 IMap<String, String> get after;/// The labels it left.
 DraftLabels get labels;/// The texts of those files before; a file not here was new.
 IMap<String, String> get before;/// The labels before; null: the project was new.
 DraftLabels? get was;
/// Create a copy of DraftApplied
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$DraftAppliedCopyWith<DraftApplied> get copyWith => _$DraftAppliedCopyWithImpl<DraftApplied>(this as DraftApplied, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as DraftApplied;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is DraftApplied&&(identical(other.project, _this.project) || other.project == _this.project)&&(identical(other.manifest, _this.manifest) || other.manifest == _this.manifest)&&(identical(other.after, _this.after) || other.after == _this.after)&&(identical(other.labels, _this.labels) || other.labels == _this.labels)&&(identical(other.before, _this.before) || other.before == _this.before)&&(identical(other.was, _this.was) || other.was == _this.was));
}


@override
int get hashCode {
  final _this = this as DraftApplied;
  return Object.hash(runtimeType,_this.project,_this.manifest,_this.after,_this.labels,_this.before,_this.was);
}

@override
String toString() {
  final _this = this as DraftApplied;
  return 'DraftApplied(project: ${_this.project}, manifest: ${_this.manifest}, after: ${_this.after}, labels: ${_this.labels}, before: ${_this.before}, was: ${_this.was})';
}


}

/// @nodoc
abstract mixin class $DraftAppliedCopyWith<$Res>  {
  factory $DraftAppliedCopyWith(DraftApplied value, $Res Function(DraftApplied) _then) = _$DraftAppliedCopyWithImpl;
@useResult
$Res call({
 String project, String manifest, IMap<String, String> after, DraftLabels labels, IMap<String, String> before, DraftLabels? was
});


$DraftLabelsCopyWith<$Res> get labels;$DraftLabelsCopyWith<$Res>? get was;

}
/// @nodoc
class _$DraftAppliedCopyWithImpl<$Res>
    implements $DraftAppliedCopyWith<$Res> {
  _$DraftAppliedCopyWithImpl(this._self, this._then);

  final DraftApplied _self;
  final $Res Function(DraftApplied) _then;

/// Create a copy of DraftApplied
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') @override $Res call({Object? project = null,Object? manifest = null,Object? after = null,Object? labels = null,Object? before = null,Object? was = freezed,}) {
  return _then(DraftApplied(
project: null == project ? _self.project : project // ignore: cast_nullable_to_non_nullable
as String,manifest: null == manifest ? _self.manifest : manifest // ignore: cast_nullable_to_non_nullable
as String,after: null == after ? _self.after : after // ignore: cast_nullable_to_non_nullable
as IMap<String, String>,labels: null == labels ? _self.labels : labels // ignore: cast_nullable_to_non_nullable
as DraftLabels,before: null == before ? _self.before : before // ignore: cast_nullable_to_non_nullable
as IMap<String, String>,was: freezed == was ? _self.was : was // ignore: cast_nullable_to_non_nullable
as DraftLabels?,
  ));
}
/// Create a copy of DraftApplied
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$DraftLabelsCopyWith<$Res> get labels {
  
  return $DraftLabelsCopyWith<$Res>(_self.labels, (value) {
    return _then(_self.copyWith(labels: value));
  });
}/// Create a copy of DraftApplied
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$DraftLabelsCopyWith<$Res>? get was {
    if (_self.was == null) {
    return null;
  }

  return $DraftLabelsCopyWith<$Res>(_self.was!, (value) {
    return _then(_self.copyWith(was: value));
  });
}
}



/// @nodoc


class _DraftApplied implements DraftApplied {
  const _DraftApplied({required this.project, required this.manifest, required this.after, required this.labels, this.before = const IMapConst({}), this.was});
  

@override final  String project;
/// The file name of the project's manifest.
@override final  String manifest;
/// The SHA-256 of every text it wrote, by file name.
@override final  IMap<String, String> after;
/// The labels it left.
@override final  DraftLabels labels;
/// The texts of those files before; a file not here was new.
@override@JsonKey() final  IMap<String, String> before;
/// The labels before; null: the project was new.
@override final  DraftLabels? was;

/// Create a copy of DraftApplied
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
_$DraftAppliedCopyWith<_DraftApplied> get copyWith => __$DraftAppliedCopyWithImpl<_DraftApplied>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is _DraftApplied&&(identical(other.project, project) || other.project == project)&&(identical(other.manifest, manifest) || other.manifest == manifest)&&(identical(other.after, after) || other.after == after)&&(identical(other.labels, labels) || other.labels == labels)&&(identical(other.before, before) || other.before == before)&&(identical(other.was, was) || other.was == was));
}


@override
int get hashCode {
    return Object.hash(runtimeType,project,manifest,after,labels,before,was);
}

@override
String toString() {
    return 'DraftApplied(project: $project, manifest: $manifest, after: $after, labels: $labels, before: $before, was: $was)';
}


}

/// @nodoc
abstract mixin class _$DraftAppliedCopyWith<$Res> implements $DraftAppliedCopyWith<$Res> {
  factory _$DraftAppliedCopyWith(_DraftApplied value, $Res Function(_DraftApplied) _then) = __$DraftAppliedCopyWithImpl;
@override @useResult
$Res call({
 String project, String manifest, IMap<String, String> after, DraftLabels labels, IMap<String, String> before, DraftLabels? was
});


@override $DraftLabelsCopyWith<$Res> get labels;@override $DraftLabelsCopyWith<$Res>? get was;

}
/// @nodoc
class __$DraftAppliedCopyWithImpl<$Res>
    implements _$DraftAppliedCopyWith<$Res> {
  __$DraftAppliedCopyWithImpl(this._self, this._then);

  final _DraftApplied _self;
  final $Res Function(_DraftApplied) _then;

/// Create a copy of DraftApplied
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? project = null,Object? manifest = null,Object? after = null,Object? labels = null,Object? before = null,Object? was = freezed,}) {
  return _then(_DraftApplied(
project: null == project ? _self.project : project // ignore: cast_nullable_to_non_nullable
as String,manifest: null == manifest ? _self.manifest : manifest // ignore: cast_nullable_to_non_nullable
as String,after: null == after ? _self.after : after // ignore: cast_nullable_to_non_nullable
as IMap<String, String>,labels: null == labels ? _self.labels : labels // ignore: cast_nullable_to_non_nullable
as DraftLabels,before: null == before ? _self.before : before // ignore: cast_nullable_to_non_nullable
as IMap<String, String>,was: freezed == was ? _self.was : was // ignore: cast_nullable_to_non_nullable
as DraftLabels?,
  ));
}

/// Create a copy of DraftApplied
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$DraftLabelsCopyWith<$Res> get labels {
  
  return $DraftLabelsCopyWith<$Res>(_self.labels, (value) {
    return _then(_self.copyWith(labels: value));
  });
}/// Create a copy of DraftApplied
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$DraftLabelsCopyWith<$Res>? get was {
    if (_self.was == null) {
    return null;
  }

  return $DraftLabelsCopyWith<$Res>(_self.was!, (value) {
    return _then(_self.copyWith(was: value));
  });
}
}

// dart format on
