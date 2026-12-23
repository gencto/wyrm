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
 String? get selected;/// The number of the next draft (`d-<next>`); never given twice.
 int get next;/// The change of the draft on screen, from 0, and which text of it.
 int get change; DraftSide get side;/// What Studio's store or the broker holds of what the draft on screen
/// changes; null while it is not read. A project open in the builder
/// is read there.
 DraftBase? get base;/// Accept waits a moment: no hand of the person made what is on screen.
 DraftGuard? get guard;/// The parameters of the page on screen: the first child of each
/// parameter's node.
 IMap<String, String> get params;/// The values the page on screen reads: path → value.
 IMap<String, Object> get data;
/// Create a copy of DraftsState
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$DraftsStateCopyWith<DraftsState> get copyWith => _$DraftsStateCopyWithImpl<DraftsState>(this as DraftsState, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as DraftsState;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is DraftsState&&const DeepCollectionEquality().equals(other.inbox, _this.inbox)&&(identical(other.selected, _this.selected) || other.selected == _this.selected)&&(identical(other.next, _this.next) || other.next == _this.next)&&(identical(other.change, _this.change) || other.change == _this.change)&&(identical(other.side, _this.side) || other.side == _this.side)&&(identical(other.base, _this.base) || other.base == _this.base)&&(identical(other.guard, _this.guard) || other.guard == _this.guard)&&(identical(other.params, _this.params) || other.params == _this.params)&&(identical(other.data, _this.data) || other.data == _this.data));
}


@override
int get hashCode {
  final _this = this as DraftsState;
  return Object.hash(runtimeType,const DeepCollectionEquality().hash(_this.inbox),_this.selected,_this.next,_this.change,_this.side,_this.base,_this.guard,_this.params,_this.data);
}

@override
String toString() {
  final _this = this as DraftsState;
  return 'DraftsState(inbox: ${_this.inbox}, selected: ${_this.selected}, next: ${_this.next}, change: ${_this.change}, side: ${_this.side}, base: ${_this.base}, guard: ${_this.guard}, params: ${_this.params}, data: ${_this.data})';
}


}

/// @nodoc
abstract mixin class $DraftsStateCopyWith<$Res>  {
  factory $DraftsStateCopyWith(DraftsState value, $Res Function(DraftsState) _then) = _$DraftsStateCopyWithImpl;
@useResult
$Res call({
 IList<InboxDraft> inbox, String? selected, int next, int change, DraftSide side, DraftBase? base, DraftGuard? guard, IMap<String, String> params, IMap<String, Object> data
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
@pragma('vm:prefer-inline') @override $Res call({Object? inbox = null,Object? selected = freezed,Object? next = null,Object? change = null,Object? side = null,Object? base = freezed,Object? guard = freezed,Object? params = null,Object? data = null,}) {
  return _then(DraftsState(
inbox: null == inbox ? _self.inbox : inbox // ignore: cast_nullable_to_non_nullable
as IList<InboxDraft>,selected: freezed == selected ? _self.selected : selected // ignore: cast_nullable_to_non_nullable
as String?,next: null == next ? _self.next : next // ignore: cast_nullable_to_non_nullable
as int,change: null == change ? _self.change : change // ignore: cast_nullable_to_non_nullable
as int,side: null == side ? _self.side : side // ignore: cast_nullable_to_non_nullable
as DraftSide,base: freezed == base ? _self.base : base // ignore: cast_nullable_to_non_nullable
as DraftBase?,guard: freezed == guard ? _self.guard : guard // ignore: cast_nullable_to_non_nullable
as DraftGuard?,params: null == params ? _self.params : params // ignore: cast_nullable_to_non_nullable
as IMap<String, String>,data: null == data ? _self.data : data // ignore: cast_nullable_to_non_nullable
as IMap<String, Object>,
  ));
}

}



/// @nodoc


class _DraftsState implements DraftsState {
  const _DraftsState({this.inbox = const IListConst([]), this.selected, this.next = 1, this.change = 0, this.side = DraftSide.proposed, this.base, this.guard, this.params = const IMapConst({}), this.data = const IMapConst({})});
  

/// The drafts kept, the newest first.
@override@JsonKey() final  IList<InboxDraft> inbox;
/// The id of the draft on screen.
@override final  String? selected;
/// The number of the next draft (`d-<next>`); never given twice.
@override@JsonKey() final  int next;
/// The change of the draft on screen, from 0, and which text of it.
@override@JsonKey() final  int change;
@override@JsonKey() final  DraftSide side;
/// What Studio's store or the broker holds of what the draft on screen
/// changes; null while it is not read. A project open in the builder
/// is read there.
@override final  DraftBase? base;
/// Accept waits a moment: no hand of the person made what is on screen.
@override final  DraftGuard? guard;
/// The parameters of the page on screen: the first child of each
/// parameter's node.
@override@JsonKey() final  IMap<String, String> params;
/// The values the page on screen reads: path → value.
@override@JsonKey() final  IMap<String, Object> data;

/// Create a copy of DraftsState
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
_$DraftsStateCopyWith<_DraftsState> get copyWith => __$DraftsStateCopyWithImpl<_DraftsState>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is _DraftsState&&const DeepCollectionEquality().equals(other.inbox, inbox)&&(identical(other.selected, selected) || other.selected == selected)&&(identical(other.next, next) || other.next == next)&&(identical(other.change, change) || other.change == change)&&(identical(other.side, side) || other.side == side)&&(identical(other.base, base) || other.base == base)&&(identical(other.guard, guard) || other.guard == guard)&&(identical(other.params, params) || other.params == params)&&(identical(other.data, data) || other.data == data));
}


@override
int get hashCode {
    return Object.hash(runtimeType,const DeepCollectionEquality().hash(inbox),selected,next,change,side,base,guard,params,data);
}

@override
String toString() {
    return 'DraftsState(inbox: $inbox, selected: $selected, next: $next, change: $change, side: $side, base: $base, guard: $guard, params: $params, data: $data)';
}


}

/// @nodoc
abstract mixin class _$DraftsStateCopyWith<$Res> implements $DraftsStateCopyWith<$Res> {
  factory _$DraftsStateCopyWith(_DraftsState value, $Res Function(_DraftsState) _then) = __$DraftsStateCopyWithImpl;
@override @useResult
$Res call({
 IList<InboxDraft> inbox, String? selected, int next, int change, DraftSide side, DraftBase? base, DraftGuard? guard, IMap<String, String> params, IMap<String, Object> data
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
@override @pragma('vm:prefer-inline') $Res call({Object? inbox = null,Object? selected = freezed,Object? next = null,Object? change = null,Object? side = null,Object? base = freezed,Object? guard = freezed,Object? params = null,Object? data = null,}) {
  return _then(_DraftsState(
inbox: null == inbox ? _self.inbox : inbox // ignore: cast_nullable_to_non_nullable
as IList<InboxDraft>,selected: freezed == selected ? _self.selected : selected // ignore: cast_nullable_to_non_nullable
as String?,next: null == next ? _self.next : next // ignore: cast_nullable_to_non_nullable
as int,change: null == change ? _self.change : change // ignore: cast_nullable_to_non_nullable
as int,side: null == side ? _self.side : side // ignore: cast_nullable_to_non_nullable
as DraftSide,base: freezed == base ? _self.base : base // ignore: cast_nullable_to_non_nullable
as DraftBase?,guard: freezed == guard ? _self.guard : guard // ignore: cast_nullable_to_non_nullable
as DraftGuard?,params: null == params ? _self.params : params // ignore: cast_nullable_to_non_nullable
as IMap<String, String>,data: null == data ? _self.data : data // ignore: cast_nullable_to_non_nullable
as IMap<String, Object>,
  ));
}


}

// dart format on
