# A page of a view: how it is written

A page is a list of A2UI messages: one `createSurface` with a `surfaceId` and `catalogId` `wyrm:views/0.1`, then `updateComponents` with the same `surfaceId` and all its components. Every message has `"version": "v0.9.1"`. A component is `{"id", "component": "<part>", …properties}`; one has the id `root`, and every other is reached from it through `children`. `ui_catalog` with the part `example` gives a whole page.

- **A path is a key.** A property that shows a value takes `{"path": "/wy/<site>/downstream/<link>/…"}`: the node's full key with a leading `/`. Never write a value you read into the page. Use only keys you read in the tree.
- **One card per child.** `"children": {"path": "/wy/…/<node>/~children", "componentId": "<template>"}` repeats a component for each child. Inside it `{"path": "temp"}` is relative to the child, `{"path": "$name"}` its name, `{"path": "$key"}` its key.
- **Page parameters.** `{device}` inside a path is the parameter `device` of the page.
- **Actions** are events: `wyrm.set` with `{key, value}` (`{"path": "$value"}` is the control's new value), `wyrm.invoke` with `{key, action, args?}`, `wyrm.open` with `{page, params}`. Give `confirm` (a sentence) to a button that changes the plant. A page sets values only when the person allowed it for the project.
- **Conditions.** `showWhen` on a part, `rules` on Value, Lamp, Symbol, Text, Shape and Pipe: `{"path", "equals" | "not" | "above" | "below"}`; a rule gives a `state`: normal, on, warn, alarm, off.
- **No looks.** There is no colour, font or pixel size to set: the theme and the screen's density decide. Choose parts and their variants.
- Unit and decimals come from the node when they are left out.
- Prefer a `Grid` with `cells` for a dashboard and a `Canvas` for a mimic; keep one page to what one glance can take.

## Parts

- `Column`: its children one under another.
- `Row`: its children side by side; `weights` share the width.
- `Grid`: 12 columns; `cells` say how wide and high each child is.
- `Canvas`: a mimic sheet of a fixed size in its own units, scaled to the width; `boxes` place the children.
- `Stack`: children over one another; `boxes` in percent of its area.
- `Card`: a titled frame around children; its `action` can open a page.
- `Text`: a heading, a paragraph or a caption.
- `Value`: one live value with a label, a unit and limits.
- `Lamp`: on or off, with words for each.
- `Symbol`: a pump, a valve, a motor, a fan or a tank with its state.
- `Trend`: the history of one or more keys as lines.
- `AlarmList`: the active alarms.
- `Image`: a picture from an http or https address.
- `Shape`: the outline of a vessel, a room or a zone in a mimic.
- `Pipe`: a line between symbols in a mimic.
- `Switch`: sets a point that is on or off.
- `Slider`: sets a number between `min` and `max`.
- `Button`: runs one action.
- `Artifact`: an HTML file of the project in a frame of its own; for what no other part can draw. Leave `allowWrites` out: a person gives it.
