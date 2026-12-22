import 'package:equatable/equatable.dart';
import 'package:flutter/widgets.dart' show Offset;

import 'block_palette.dart';
import 'flow_block_view.dart';
import 'row_value.dart';
import 'shortcut_card.dart';

/// Where a palette entry is placed (spec §2, §18): one intent, carried by
/// a `ValueChanged<Place>`.
sealed class Place extends Equatable {
  const Place();
}

/// Tapped in the palette: where the editor puts a new block.
final class PlaceTapped extends Place {
  const PlaceTapped();

  @override
  List<Object?> get props => [];
}

/// Let go on the canvas at ([x], [y]) (canvas units, on the grid);
/// [write]: a writable point placed as a block that writes it.
final class PlaceOnCanvas extends Place {
  const PlaceOnCanvas(this.x, this.y, {this.write = false});

  final double x;
  final double y;
  final bool write;

  @override
  List<Object?> get props => [x, y, write];
}

/// A point let go on input [port] of block [block]: a block that reads it,
/// wired into that input.
final class PlaceOnInput extends Place {
  const PlaceOnInput(this.block, this.port);

  final String block;
  final String port;

  @override
  List<Object?> get props => [block, port];
}

// ---------- the canvas (spec §3–§5, §12–§14) ----------

/// A row of a block as the canvas draws it: the block, and the row's place
/// among its rows (0 is the first). The canvas reports a row this way; the
/// app knows which field stands there.
final class RowRef extends Equatable {
  const RowRef(this.block, this.row);

  final String block;
  final int row;

  @override
  List<Object?> get props => [block, row];
}

/// An end of a wire: engine port [port] of block [block].
final class PortRefVm extends Equatable {
  const PortRefVm(this.block, this.port);

  final String block;
  final String port;

  @override
  List<Object?> get props => [block, port];
}

/// A wire dragged from [from] let go on input [port] of block [block]:
/// binds it.
final class WireDropped extends Equatable {
  const WireDropped(this.from, this.block, this.port);

  final FieldRefVm from;
  final String block;
  final String port;

  @override
  List<Object?> get props => [from, block, port];
}

/// Which wire: its ends, with the copy of an instance made once per item
/// it reads ([fromCopy]) or feeds ([toCopy]). An input may have a wire of
/// each copy, all between the same two ports (flow-editor.md §31).
final class WireRefVm extends Equatable {
  const WireRefVm(this.from, this.to, {this.fromCopy, this.toCopy});

  final PortRefVm from;
  final int? fromCopy;
  final PortRefVm to;
  final int? toCopy;

  @override
  List<Object?> get props => [from, fromCopy, to, toCopy];
}

/// [wire], picked up and let go on input [to]: moves it.
final class WireMoved extends Equatable {
  const WireMoved(this.wire, this.to);

  final WireRefVm wire;
  final PortRefVm to;

  @override
  List<Object?> get props => [wire, to];
}

/// The bound input at row [row] let go of [wire]; null: of the wire it
/// shows.
final class WireUnbound extends Equatable {
  const WireUnbound(this.row, [this.wire]);

  final RowRef row;
  final WireRefVm? wire;

  @override
  List<Object?> get props => [row, wire];
}

/// Whether row [to] (drawn as [row]) takes a wire from [from]: the question
/// a dragged wire asks of the row it is over. [replacing] is the wire
/// picked up, as it was.
final class BindAsk extends Equatable {
  const BindAsk(this.from, this.to, this.row, {this.replacing});

  final FieldRefVm from;
  final RowRef to;
  final FieldRowVm row;
  final WireRefVm? replacing;

  @override
  List<Object?> get props => [from, to, row, replacing];
}

/// Blocks let go at their new top-left corners, by block id: a drag of the
/// selection, or ([nudge]) a step of the arrow keys.
final class BlocksMoved extends Equatable {
  const BlocksMoved(this.to, {required this.nudge});

  final Map<String, Offset> to;
  final bool nudge;

  @override
  List<Object?> get props => [to, nudge];
}

/// A marquee or Select all: the blocks [ids] alone, added ([add]) or
/// switched in and out ([toggle]).
final class BlocksSelected extends Equatable {
  const BlocksSelected(this.ids, {required this.add, required this.toggle});

  final Set<String> ids;
  final bool add;
  final bool toggle;

  @override
  List<Object?> get props => [ids, add, toggle];
}

/// A command the canvas does not do by itself (copy, paste, delete, undo,
/// deploy, …), from a key or from its menu; [at] is where a paste lands
/// (canvas coordinates).
final class CanvasCommand extends Equatable {
  const CanvasCommand(this.command, {this.at});

  final FlowCommand command;
  final Offset? at;

  @override
  List<Object?> get props => [command, at];
}

/// − ([add] false) or + of block [block]'s variable inputs.
final class BlockResized extends Equatable {
  const BlockResized(this.block, {required this.add});

  final String block;
  final bool add;

  @override
  List<Object?> get props => [block, add];
}

/// The copy picker of the instance [block] asked for copy [copy] (an
/// instance with a list, flow-editor.md §31).
final class CopyPicked extends Equatable {
  const CopyPicked(this.block, this.copy);

  final String block;
  final int copy;

  @override
  List<Object?> get props => [block, copy];
}

// ---- the inspector: a row is named by its place in the inspector's rows ----

/// The inspector's row [row] (its index) was typed to [text]: a parameter,
/// an argument, an operand, a default. A row whose editor has a typed
/// value of its own (several columns, a list of conditions) hands that on
/// instead ([RowTyped.value]): [value] is then what it is set to.
final class RowTyped extends Equatable {
  const RowTyped(this.row, this.text) : value = null;
  const RowTyped.value(this.row, RowValue this.value) : text = '';

  final int row;
  final String text;
  final RowValue? value;

  @override
  List<Object?> get props => [row, text, value];
}

/// The output [from] was dropped on the inspector's row [row].
final class RowBound extends Equatable {
  const RowBound(this.row, this.from);

  final int row;
  final FieldRefVm from;

  @override
  List<Object?> get props => [row, from];
}

/// The pin of the inspector's row [row] turned [on] or off.
final class RowPinned extends Equatable {
  const RowPinned(this.row, {required this.on});

  final int row;
  final bool on;

  @override
  List<Object?> get props => [row, on];
}

/// The palette's entry at place [entry] (in [BlockPalette.entries]) placed
/// at [place].
final class EntryPlaced extends Equatable {
  const EntryPlaced(this.entry, this.place);

  final int entry;
  final Place place;

  @override
  List<Object?> get props => [entry, place];
}

/// [item] of the menu of the palette's entry at place [entry] picked.
final class EntryMenuPicked extends Equatable {
  const EntryMenuPicked(this.entry, this.item);

  final int entry;
  final MyBlockItemVm item;

  @override
  List<Object?> get props => [entry, item];
}

/// The custom block of the palette's entry at place [entry] renamed to
/// [name].
final class EntryRenamed extends Equatable {
  const EntryRenamed(this.entry, this.name);

  final int entry;
  final String name;

  @override
  List<Object?> get props => [entry, name];
}

/// The Tree tab's row at place [row] (in [BlockPalette.tree]) placed at
/// [place].
final class TreeRowPlaced extends Equatable {
  const TreeRowPlaced(this.row, this.place);

  final int row;
  final Place place;

  @override
  List<Object?> get props => [row, place];
}
