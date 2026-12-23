// GENERATED CODE - DO NOT MODIFY BY HAND
// coverage:ignore-file
// ignore_for_file: type=lint, type=warning, deprecated_member_use, deprecated_member_use_from_same_package
// ignore_for_file: unused_element, deprecated_member_use, deprecated_member_use_from_same_package, use_function_type_syntax_for_parameters, unnecessary_const, avoid_init_to_null, invalid_override_different_default_values_named, prefer_expression_function_bodies, annotate_overrides, invalid_annotation_target, unnecessary_question_mark

part of 'refused_draft.dart';

// **************************************************************************
// FreezedGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// dart format off
T _$identity<T>(T value) => value;
/// @nodoc
mixin _$RefusedDraft {

/// Its title; null when the draft did not read.
 String? get title;/// What was wrong with it; one at least is bad.
 IList<DraftFault> get faults;
/// Create a copy of RefusedDraft
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$RefusedDraftCopyWith<RefusedDraft> get copyWith => _$RefusedDraftCopyWithImpl<RefusedDraft>(this as RefusedDraft, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as RefusedDraft;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is RefusedDraft&&(identical(other.title, _this.title) || other.title == _this.title)&&const DeepCollectionEquality().equals(other.faults, _this.faults));
}


@override
int get hashCode {
  final _this = this as RefusedDraft;
  return Object.hash(runtimeType,_this.title,const DeepCollectionEquality().hash(_this.faults));
}

@override
String toString() {
  final _this = this as RefusedDraft;
  return 'RefusedDraft(title: ${_this.title}, faults: ${_this.faults})';
}


}

/// @nodoc
abstract mixin class $RefusedDraftCopyWith<$Res>  {
  factory $RefusedDraftCopyWith(RefusedDraft value, $Res Function(RefusedDraft) _then) = _$RefusedDraftCopyWithImpl;
@useResult
$Res call({
 String? title, IList<DraftFault> faults
});




}
/// @nodoc
class _$RefusedDraftCopyWithImpl<$Res>
    implements $RefusedDraftCopyWith<$Res> {
  _$RefusedDraftCopyWithImpl(this._self, this._then);

  final RefusedDraft _self;
  final $Res Function(RefusedDraft) _then;

/// Create a copy of RefusedDraft
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') @override $Res call({Object? title = freezed,Object? faults = null,}) {
  return _then(RefusedDraft(
title: freezed == title ? _self.title : title // ignore: cast_nullable_to_non_nullable
as String?,faults: null == faults ? _self.faults : faults // ignore: cast_nullable_to_non_nullable
as IList<DraftFault>,
  ));
}

}



/// @nodoc


class _RefusedDraft implements RefusedDraft {
  const _RefusedDraft({this.title, this.faults = const IListConst([])});
  

/// Its title; null when the draft did not read.
@override final  String? title;
/// What was wrong with it; one at least is bad.
@override@JsonKey() final  IList<DraftFault> faults;

/// Create a copy of RefusedDraft
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
_$RefusedDraftCopyWith<_RefusedDraft> get copyWith => __$RefusedDraftCopyWithImpl<_RefusedDraft>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is _RefusedDraft&&(identical(other.title, title) || other.title == title)&&const DeepCollectionEquality().equals(other.faults, faults));
}


@override
int get hashCode {
    return Object.hash(runtimeType,title,const DeepCollectionEquality().hash(faults));
}

@override
String toString() {
    return 'RefusedDraft(title: $title, faults: $faults)';
}


}

/// @nodoc
abstract mixin class _$RefusedDraftCopyWith<$Res> implements $RefusedDraftCopyWith<$Res> {
  factory _$RefusedDraftCopyWith(_RefusedDraft value, $Res Function(_RefusedDraft) _then) = __$RefusedDraftCopyWithImpl;
@override @useResult
$Res call({
 String? title, IList<DraftFault> faults
});




}
/// @nodoc
class __$RefusedDraftCopyWithImpl<$Res>
    implements _$RefusedDraftCopyWith<$Res> {
  __$RefusedDraftCopyWithImpl(this._self, this._then);

  final _RefusedDraft _self;
  final $Res Function(_RefusedDraft) _then;

/// Create a copy of RefusedDraft
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? title = freezed,Object? faults = null,}) {
  return _then(_RefusedDraft(
title: freezed == title ? _self.title : title // ignore: cast_nullable_to_non_nullable
as String?,faults: null == faults ? _self.faults : faults // ignore: cast_nullable_to_non_nullable
as IList<DraftFault>,
  ));
}


}

// dart format on
