// GENERATED CODE - DO NOT MODIFY BY HAND
// coverage:ignore-file
// ignore_for_file: type=lint, type=warning, deprecated_member_use, deprecated_member_use_from_same_package
// ignore_for_file: unused_element, deprecated_member_use, deprecated_member_use_from_same_package, use_function_type_syntax_for_parameters, unnecessary_const, avoid_init_to_null, invalid_override_different_default_values_named, prefer_expression_function_bodies, annotate_overrides, invalid_annotation_target, unnecessary_question_mark

part of 'drafts_state.dart';

// **************************************************************************
// FreezedGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// dart format off
T _$identity<T>(T value) => value;
/// @nodoc
mixin _$DraftsState {

/// The drafts kept, the newest first.
 IList<InboxDraft> get inbox;/// The id of the draft on screen.
 String? get selected;
/// Create a copy of DraftsState
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$DraftsStateCopyWith<DraftsState> get copyWith => _$DraftsStateCopyWithImpl<DraftsState>(this as DraftsState, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as DraftsState;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is DraftsState&&const DeepCollectionEquality().equals(other.inbox, _this.inbox)&&(identical(other.selected, _this.selected) || other.selected == _this.selected));
}


@override
int get hashCode {
  final _this = this as DraftsState;
  return Object.hash(runtimeType,const DeepCollectionEquality().hash(_this.inbox),_this.selected);
}

@override
String toString() {
  final _this = this as DraftsState;
  return 'DraftsState(inbox: ${_this.inbox}, selected: ${_this.selected})';
}


}

/// @nodoc
abstract mixin class $DraftsStateCopyWith<$Res>  {
  factory $DraftsStateCopyWith(DraftsState value, $Res Function(DraftsState) _then) = _$DraftsStateCopyWithImpl;
@useResult
$Res call({
 IList<InboxDraft> inbox, String? selected
});




}
/// @nodoc
class _$DraftsStateCopyWithImpl<$Res>
    implements $DraftsStateCopyWith<$Res> {
  _$DraftsStateCopyWithImpl(this._self, this._then);

  final DraftsState _self;
  final $Res Function(DraftsState) _then;

/// Create a copy of DraftsState
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') @override $Res call({Object? inbox = null,Object? selected = freezed,}) {
  return _then(DraftsState(
inbox: null == inbox ? _self.inbox : inbox // ignore: cast_nullable_to_non_nullable
as IList<InboxDraft>,selected: freezed == selected ? _self.selected : selected // ignore: cast_nullable_to_non_nullable
as String?,
  ));
}

}



/// @nodoc


class _DraftsState implements DraftsState {
  const _DraftsState({this.inbox = const IListConst([]), this.selected});
  

/// The drafts kept, the newest first.
@override@JsonKey() final  IList<InboxDraft> inbox;
/// The id of the draft on screen.
@override final  String? selected;

/// Create a copy of DraftsState
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
_$DraftsStateCopyWith<_DraftsState> get copyWith => __$DraftsStateCopyWithImpl<_DraftsState>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is _DraftsState&&const DeepCollectionEquality().equals(other.inbox, inbox)&&(identical(other.selected, selected) || other.selected == selected));
}


@override
int get hashCode {
    return Object.hash(runtimeType,const DeepCollectionEquality().hash(inbox),selected);
}

@override
String toString() {
    return 'DraftsState(inbox: $inbox, selected: $selected)';
}


}

/// @nodoc
abstract mixin class _$DraftsStateCopyWith<$Res> implements $DraftsStateCopyWith<$Res> {
  factory _$DraftsStateCopyWith(_DraftsState value, $Res Function(_DraftsState) _then) = __$DraftsStateCopyWithImpl;
@override @useResult
$Res call({
 IList<InboxDraft> inbox, String? selected
});




}
/// @nodoc
class __$DraftsStateCopyWithImpl<$Res>
    implements _$DraftsStateCopyWith<$Res> {
  __$DraftsStateCopyWithImpl(this._self, this._then);

  final _DraftsState _self;
  final $Res Function(_DraftsState) _then;

/// Create a copy of DraftsState
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? inbox = null,Object? selected = freezed,}) {
  return _then(_DraftsState(
inbox: null == inbox ? _self.inbox : inbox // ignore: cast_nullable_to_non_nullable
as IList<InboxDraft>,selected: freezed == selected ? _self.selected : selected // ignore: cast_nullable_to_non_nullable
as String?,
  ));
}


}

// dart format on
