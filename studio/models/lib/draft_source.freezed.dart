// GENERATED CODE - DO NOT MODIFY BY HAND
// coverage:ignore-file
// ignore_for_file: type=lint, type=warning, deprecated_member_use, deprecated_member_use_from_same_package
// ignore_for_file: unused_element, deprecated_member_use, deprecated_member_use_from_same_package, use_function_type_syntax_for_parameters, unnecessary_const, avoid_init_to_null, invalid_override_different_default_values_named, prefer_expression_function_bodies, annotate_overrides, invalid_annotation_target, unnecessary_question_mark

part of 'draft_source.dart';

// **************************************************************************
// FreezedGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// dart format off
T _$identity<T>(T value) => value;
/// @nodoc
mixin _$DraftSource {





@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is DraftSource);
}


@override
int get hashCode => runtimeType.hashCode;

@override
String toString() {
    return 'DraftSource()';
}


}

/// @nodoc
class $DraftSourceCopyWith<$Res>  {
$DraftSourceCopyWith(DraftSource _, $Res Function(DraftSource) __);
}



/// @nodoc


class ChatDraftSource implements DraftSource {
  const ChatDraftSource({required this.link, required this.task});
  

 final  String link;
 final  String task;

/// Create a copy of DraftSource
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$ChatDraftSourceCopyWith<ChatDraftSource> get copyWith => _$ChatDraftSourceCopyWithImpl<ChatDraftSource>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is ChatDraftSource&&(identical(other.link, link) || other.link == link)&&(identical(other.task, task) || other.task == task));
}


@override
int get hashCode {
    return Object.hash(runtimeType,link,task);
}

@override
String toString() {
    return 'DraftSource.chat(link: $link, task: $task)';
}


}

/// @nodoc
abstract mixin class $ChatDraftSourceCopyWith<$Res> implements $DraftSourceCopyWith<$Res> {
  factory $ChatDraftSourceCopyWith(ChatDraftSource value, $Res Function(ChatDraftSource) _then) = _$ChatDraftSourceCopyWithImpl;
@useResult
$Res call({
 String link, String task
});




}
/// @nodoc
class _$ChatDraftSourceCopyWithImpl<$Res>
    implements $ChatDraftSourceCopyWith<$Res> {
  _$ChatDraftSourceCopyWithImpl(this._self, this._then);

  final ChatDraftSource _self;
  final $Res Function(ChatDraftSource) _then;

/// Create a copy of DraftSource
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? link = null,Object? task = null,}) {
  return _then(ChatDraftSource(
link: null == link ? _self.link : link // ignore: cast_nullable_to_non_nullable
as String,task: null == task ? _self.task : task // ignore: cast_nullable_to_non_nullable
as String,
  ));
}


}

/// @nodoc


class ClientDraftSource implements DraftSource {
  const ClientDraftSource({required this.name, this.id});
  

 final  String name;
 final  String? id;

/// Create a copy of DraftSource
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$ClientDraftSourceCopyWith<ClientDraftSource> get copyWith => _$ClientDraftSourceCopyWithImpl<ClientDraftSource>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is ClientDraftSource&&(identical(other.name, name) || other.name == name)&&(identical(other.id, id) || other.id == id));
}


@override
int get hashCode {
    return Object.hash(runtimeType,name,id);
}

@override
String toString() {
    return 'DraftSource.client(name: $name, id: $id)';
}


}

/// @nodoc
abstract mixin class $ClientDraftSourceCopyWith<$Res> implements $DraftSourceCopyWith<$Res> {
  factory $ClientDraftSourceCopyWith(ClientDraftSource value, $Res Function(ClientDraftSource) _then) = _$ClientDraftSourceCopyWithImpl;
@useResult
$Res call({
 String name, String? id
});




}
/// @nodoc
class _$ClientDraftSourceCopyWithImpl<$Res>
    implements $ClientDraftSourceCopyWith<$Res> {
  _$ClientDraftSourceCopyWithImpl(this._self, this._then);

  final ClientDraftSource _self;
  final $Res Function(ClientDraftSource) _then;

/// Create a copy of DraftSource
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? name = null,Object? id = freezed,}) {
  return _then(ClientDraftSource(
name: null == name ? _self.name : name // ignore: cast_nullable_to_non_nullable
as String,id: freezed == id ? _self.id : id // ignore: cast_nullable_to_non_nullable
as String?,
  ));
}


}

// dart format on
