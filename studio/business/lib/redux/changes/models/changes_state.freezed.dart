// GENERATED CODE - DO NOT MODIFY BY HAND
// coverage:ignore-file
// ignore_for_file: type=lint, type=warning, deprecated_member_use, deprecated_member_use_from_same_package
// ignore_for_file: unused_element, deprecated_member_use, deprecated_member_use_from_same_package, use_function_type_syntax_for_parameters, unnecessary_const, avoid_init_to_null, invalid_override_different_default_values_named, prefer_expression_function_bodies, annotate_overrides, invalid_annotation_target, unnecessary_question_mark

part of 'changes_state.dart';

// **************************************************************************
// FreezedGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// dart format off
T _$identity<T>(T value) => value;
/// @nodoc
mixin _$ChangesState {

 IMap<String, StagedChange> get table; IList<String> get view; bool get open; ApplyRefusal? get message; IList<AnsweredAction> get answered;
/// Create a copy of ChangesState
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$ChangesStateCopyWith<ChangesState> get copyWith => _$ChangesStateCopyWithImpl<ChangesState>(this as ChangesState, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as ChangesState;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is ChangesState&&(identical(other.table, _this.table) || other.table == _this.table)&&const DeepCollectionEquality().equals(other.view, _this.view)&&(identical(other.open, _this.open) || other.open == _this.open)&&(identical(other.message, _this.message) || other.message == _this.message)&&const DeepCollectionEquality().equals(other.answered, _this.answered));
}


@override
int get hashCode {
  final _this = this as ChangesState;
  return Object.hash(runtimeType,_this.table,const DeepCollectionEquality().hash(_this.view),_this.open,_this.message,const DeepCollectionEquality().hash(_this.answered));
}

@override
String toString() {
  final _this = this as ChangesState;
  return 'ChangesState(table: ${_this.table}, view: ${_this.view}, open: ${_this.open}, message: ${_this.message}, answered: ${_this.answered})';
}


}

/// @nodoc
abstract mixin class $ChangesStateCopyWith<$Res>  {
  factory $ChangesStateCopyWith(ChangesState value, $Res Function(ChangesState) _then) = _$ChangesStateCopyWithImpl;
@useResult
$Res call({
 IMap<String, StagedChange> table, IList<String> view, bool open, ApplyRefusal? message, IList<AnsweredAction> answered
});


$ApplyRefusalCopyWith<$Res>? get message;

}
/// @nodoc
class _$ChangesStateCopyWithImpl<$Res>
    implements $ChangesStateCopyWith<$Res> {
  _$ChangesStateCopyWithImpl(this._self, this._then);

  final ChangesState _self;
  final $Res Function(ChangesState) _then;

/// Create a copy of ChangesState
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') @override $Res call({Object? table = null,Object? view = null,Object? open = null,Object? message = freezed,Object? answered = null,}) {
  return _then(ChangesState(
table: null == table ? _self.table : table // ignore: cast_nullable_to_non_nullable
as IMap<String, StagedChange>,view: null == view ? _self.view : view // ignore: cast_nullable_to_non_nullable
as IList<String>,open: null == open ? _self.open : open // ignore: cast_nullable_to_non_nullable
as bool,message: freezed == message ? _self.message : message // ignore: cast_nullable_to_non_nullable
as ApplyRefusal?,answered: null == answered ? _self.answered : answered // ignore: cast_nullable_to_non_nullable
as IList<AnsweredAction>,
  ));
}
/// Create a copy of ChangesState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$ApplyRefusalCopyWith<$Res>? get message {
    if (_self.message == null) {
    return null;
  }

  return $ApplyRefusalCopyWith<$Res>(_self.message!, (value) {
    return _then(_self.copyWith(message: value));
  });
}
}



/// @nodoc


class _ChangesState implements ChangesState {
  const _ChangesState({this.table = const IMapConst({}), this.view = const IListConst([]), this.open = false, this.message, this.answered = const IListConst([])});
  

@override@JsonKey() final  IMap<String, StagedChange> table;
@override@JsonKey() final  IList<String> view;
@override@JsonKey() final  bool open;
@override final  ApplyRefusal? message;
@override@JsonKey() final  IList<AnsweredAction> answered;

/// Create a copy of ChangesState
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
_$ChangesStateCopyWith<_ChangesState> get copyWith => __$ChangesStateCopyWithImpl<_ChangesState>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is _ChangesState&&(identical(other.table, table) || other.table == table)&&const DeepCollectionEquality().equals(other.view, view)&&(identical(other.open, open) || other.open == open)&&(identical(other.message, message) || other.message == message)&&const DeepCollectionEquality().equals(other.answered, answered));
}


@override
int get hashCode {
    return Object.hash(runtimeType,table,const DeepCollectionEquality().hash(view),open,message,const DeepCollectionEquality().hash(answered));
}

@override
String toString() {
    return 'ChangesState(table: $table, view: $view, open: $open, message: $message, answered: $answered)';
}


}

/// @nodoc
abstract mixin class _$ChangesStateCopyWith<$Res> implements $ChangesStateCopyWith<$Res> {
  factory _$ChangesStateCopyWith(_ChangesState value, $Res Function(_ChangesState) _then) = __$ChangesStateCopyWithImpl;
@override @useResult
$Res call({
 IMap<String, StagedChange> table, IList<String> view, bool open, ApplyRefusal? message, IList<AnsweredAction> answered
});


@override $ApplyRefusalCopyWith<$Res>? get message;

}
/// @nodoc
class __$ChangesStateCopyWithImpl<$Res>
    implements _$ChangesStateCopyWith<$Res> {
  __$ChangesStateCopyWithImpl(this._self, this._then);

  final _ChangesState _self;
  final $Res Function(_ChangesState) _then;

/// Create a copy of ChangesState
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? table = null,Object? view = null,Object? open = null,Object? message = freezed,Object? answered = null,}) {
  return _then(_ChangesState(
table: null == table ? _self.table : table // ignore: cast_nullable_to_non_nullable
as IMap<String, StagedChange>,view: null == view ? _self.view : view // ignore: cast_nullable_to_non_nullable
as IList<String>,open: null == open ? _self.open : open // ignore: cast_nullable_to_non_nullable
as bool,message: freezed == message ? _self.message : message // ignore: cast_nullable_to_non_nullable
as ApplyRefusal?,answered: null == answered ? _self.answered : answered // ignore: cast_nullable_to_non_nullable
as IList<AnsweredAction>,
  ));
}

/// Create a copy of ChangesState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$ApplyRefusalCopyWith<$Res>? get message {
    if (_self.message == null) {
    return null;
  }

  return $ApplyRefusalCopyWith<$Res>(_self.message!, (value) {
    return _then(_self.copyWith(message: value));
  });
}
}

// dart format on
