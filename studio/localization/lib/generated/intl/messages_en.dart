// DO NOT EDIT. This is code generated via package:intl/generate_localized.dart
// This is a library that provides messages for a en locale. All the
// messages from the main program should be duplicated here with the same
// function name.

// Ignore issues from commonly used lints in this file.
// ignore_for_file:unnecessary_brace_in_string_interps, unnecessary_new
// ignore_for_file:prefer_single_quotes,comment_references, directives_ordering
// ignore_for_file:annotate_overrides,prefer_generic_function_type_aliases
// ignore_for_file:unused_import, file_names, avoid_escaping_inner_quotes
// ignore_for_file:unnecessary_string_interpolations, unnecessary_string_escapes

import 'package:intl/intl.dart';
import 'package:intl/message_lookup_by_library.dart';

final messages = new MessageLookup();

typedef String MessageIfAbsent(String messageStr, List<dynamic> args);

class MessageLookup extends MessageLookupByLibrary {
  String get localeName => 'en';

  static String m0(site) => "Access on ${site}";

  static String m1(version) => "Update to ${version}";

  static String m2(action) => "${action} answered";

  static String m3(action) =>
      "${action} did not succeed; the changes after it were not applied.";

  static String m4(n) => "${n} in";

  static String m5(example) =>
      "A key prefix the agent may propose changes under, written in full: ${example}.";

  static String m6(n) => "${n} d ago";

  static String m7(n) => "${n} h ago";

  static String m8(n) => "${n} min ago";

  static String m9(type) => "failed (${type})";

  static String m10(code) => "HTTP ${code}";

  static String m11(ms) => "${ms} ms";

  static String m12(after) => "connection refused after ${after}";

  static String m13(path) => "Saved ${path}";

  static String m14(s) => "${s} s";

  static String m15(path) =>
      "not a WYRM gateway: the field ${path} does not read";

  static String m16(id) => "not known: needs config on sys/links/${id}";

  static String m17(count) =>
      "${Intl.plural(count, one: 'Apply 1 change', other: 'Apply ${count} changes')}";

  static String m18(n) =>
      "${Intl.plural(n, one: '1 step without a tick changes something and runs with the agent\'s own key; it cannot be left out. Reject the plan to stop it.', other: '${n} steps without a tick change something and run with the agent\'s own key; they cannot be left out. Reject the plan to stop them.')}";

  static String m19(n) =>
      "${Intl.plural(n, one: 'Approve 1 change and run', other: 'Approve ${n} changes and run')}";

  static String m20(site) =>
      "This task is on site ${site}. This gateway signs approvals only for tasks of its own site. Approve it through the gateway of ${site}.";

  static String m21(why) =>
      "The approval was refused; the task still waits. ${why}";

  static String m22(step) =>
      "the arguments of step ${step} are masked: its schema is not known. Show them, then approve.";

  static String m23(n) =>
      "Show the arguments of step ${n} first: its schema is not known, so they are masked.";

  static String m24(role) =>
      "Signs one token per ticked step with your rights (${role}). Unticked steps are left out.";

  static String m25(count) => "Ask an admin for ${count}";

  static String m26(n) => "asks to join · relays ${n}";

  static String m27(sites) => "asks to relay: ${sites}";

  static String m28(kib) => "photo, ${kib} KiB";

  static String m29(time) => "Read ${time}. Kept in memory only.";

  static String m30(from, time) =>
      "From ${from}, read ${time}. Kept in memory only.";

  static String m31(code) => "refused (${code})";

  static String m32(id) =>
      "A link ${id} exists on this broker: it is replaced in place (same driver and mode), and a restore point of it is taken first.";

  static String m33(size, rights) => "About ${size} · ${rights}";

  static String m34(days) =>
      "Made while the broker runs, kept on it for ${Intl.plural(days, one: '${days} day', other: '${days} days')}. Download one or send it to a file store.";

  static String m35(name) => "Choose the folder for ${name}";

  static String m36(link) => "Back up ${link}";

  static String m37(when) => "Kept on the broker until ${when} (Backups).";

  static String m38(done, size) => "Downloading: ${done} of ${size}";

  static String m39(what) => "Backup of ${what} failed";

  static String m40(site) =>
      "It holds the site\'s keys: whoever has the file and the passphrase is an administrator of ${site}.";

  static String m41(link) => "link ${link}";

  static String m42(n) => "At least ${n} characters";

  static String m43(what) => "Backing up ${what}";

  static String m44(name) => "Remove ${name}?";

  static String m45(percent) => "being made · ${percent} %";

  static String m46(percent) => "sending · ${percent} %";

  static String m47(name) => "Saved ${name}";

  static String m48(size, n) => "${size} · sections: ${n}";

  static String m49(path) => "Saved to ${path}; SHA-256 checked.";

  static String m50(site) =>
      "sealed for ${site}: opens only on a broker with its keys";

  static String m51(error) => "Not sent: ${error}";

  static String m52(to) => "Sending to ${to}";

  static String m53(link) =>
      "One .wyrm-link file with what ${link} needs to come back, here or on another broker.";

  static String m54(site) => "Back up ${site}";

  static String m55(link) => "Back up the link ${link}";

  static String m56(days) =>
      "Kept in Backups for ${Intl.plural(days, one: '${days} day', other: '${days} days')}.";

  static String m57(days) =>
      "Downloaded in parts when it is ready; also kept on the broker for ${Intl.plural(days, one: '${days} day', other: '${days} days')}.";

  static String m58(prop, part) => "Bind ${prop} of ${part}";

  static String m59(n) =>
      "${Intl.plural(n, one: '1 block', other: '${n} blocks')}";

  static String m60(brokers, devices) =>
      "${brokers} brokers · ${devices} devices";

  static String m61(driver) => "built-in driver ${driver}";

  static String m62(version) => "Back on ${version}";

  static String m63(tried, version) =>
      "${tried} did not pass its trial start. The next start went back to ${version} and restored the control plane from the pre-update backup.";

  static String m64(version, latest) => "${version} · ${latest} is available";

  static String m65(version) => "${version} · up to date";

  static String m66(version) => "${version} · the update was rolled back";

  static String m67(version) => "${version} is on trial";

  static String m68(version) =>
      "If the new version writes a newer SCHEMA, ${version} cannot read it afterwards: a rollback restores the pre-update backup of the control plane, so changes made after the update are lost on rollback.";

  static String m69(from, to) => "Stopped on ${from}, started on ${to}";

  static String m70(version) => "${version} staged";

  static String m71(back, all, seconds) => "${back} of ${all} in ${seconds} s";

  static String m72(time) =>
      "Studio lost the gateway and tries again by itself · ${time}";

  static String m73(version) => "Open the log of ${version}";

  static String m74(site, version) => "${site} is restarting on ${version}";

  static String m75(site, version) => "Roll back ${site} to ${version}?";

  static String m76(when) => "possible until ${when}";

  static String m77(site, version) => "${site} runs ${version}";

  static String m78(version) =>
      "The update is confirmed; ${version} and the pre-update backup are kept for a rollback.";

  static String m79(n) => "${n} s";

  static String m80(version) =>
      "The new binary is staged beside the current one; ${version} stays on disk.";

  static String m81(version) =>
      "The broker stops cleanly and the service manager starts ${version} (about 5–15 s without the broker).";

  static String m82(version) =>
      "${version} runs on trial: it must have the router, the gateway and its links back within 3 min.";

  static String m83(version) =>
      "Then it confirms itself. If it does not, the next start goes back to ${version} with the backup of step 1.";

  static String m84(site, version) => "Update ${site} to wyrmd ${version}";

  static String m85(site) => "Type ${site} to confirm";

  static String m86(site) => "${site} updated";

  static String m87(site) => "Updating ${site}";

  static String m88(site) => "CA-signed · ${site} CA";

  static String m89(title) => "${title} (process)";

  static String m90(n) =>
      "${Intl.plural(n, one: '1 block becomes', other: '${n} blocks become')} one block of this flow. Wires that cross its edge become its inputs and outputs.";

  static String m91(field, names) => "${field} · ${names}";

  static String m92(count) => "${count} top-level keys";

  static String m93(rev) => "rev ${rev}";

  static String m94(rev, detail) => "rev ${rev}: ${detail}";

  static String m95(n) =>
      "${Intl.plural(n, zero: 'nothing · its guess', one: '1 change · its guess', other: '${n} changes · its guess')}";

  static String m96(count) =>
      "${Intl.plural(count, zero: 'no children', one: '1 child', other: '${count} children')}";

  static String m97(entry) => "entry ${entry} not in the zip";

  static String m98(n) => "${n} entries";

  static String m99(hosts) => "entry file missing for ${hosts}";

  static String m100(what) => "${what} is fetched by the broker";

  static String m101(kib) => "${kib} KiB";

  static String m102(kib, files) => "${kib} KiB, ${files} files";

  static String m103(id, mode, driver, site, broker, created) =>
      "${id} · ${mode} · ${driver} · from ${site} (wyrmd ${broker}, ${created})";

  static String m104(field) => "${field} is missing";

  static String m105(fields) => "missing or wrong: ${fields}";

  static String m106(name, version) =>
      "${name} ${version}: name a key segment, version 1–32 of A–Z a–z 0–9 . _ - +";

  static String m107(host) => "no entry for ${host}";

  static String m108(file) => "no ${file} at the root of the archive";

  static String m109(file) => "${file} is not JSON";

  static String m110(file, at) => "${file} is not JSON (at character ${at})";

  static String m111(file) => "${file} is not a JSON object";

  static String m112(mib) =>
      "${mib} MiB: not read by Studio; checked by the broker after the upload. Give the link its name on the next step";

  static String m113(entry) => "${entry} is not WebAssembly";

  static String m114(kind) =>
      "a backup of kind ${kind}: Add a link takes a link backup (.wyrm-link); a broker backup is restored in System";

  static String m115(name, version) => "${name} ${version}, in the file";

  static String m116(name, version) =>
      "${name} ${version} is not in the file: the broker must have it installed";

  static String m117(path) => "not relative: ${path}";

  static String m118(n) => "wyrm_link ${n}";

  static String m119(found, speak) =>
      "wyrm_link ${found}; the brokers speak ${speak}";

  static String m120(site) =>
      "sealed for ${site}: the file opens only on a broker with the keys of that site";

  static String m121(name) => "symbolic link: ${name}";

  static String m122(file) => "${file} nests deeper than a manifest may";

  static String m123(file) => "${file} nests deeper than a profile may";

  static String m124(mib, limit) => "${mib} MiB; at most ${limit} MiB";

  static String m125(mib, limit) => "${mib} MiB zipped; at most ${limit} MiB";

  static String m126(files, mib, maxFiles, maxMib) =>
      "${files} files, ${mib} MiB unpacked; at most ${maxFiles} and ${maxMib} MiB";

  static String m127(field) => "${field} is not a field this file has";

  static String m128(fields) => "unknown fields: ${fields}";

  static String m129(field, found) =>
      "${field}: ${found} is a name this Studio does not know";

  static String m130(field) =>
      "${field} is not of the form it has in a manifest";

  static String m131(field) =>
      "${field} is not of the form it has in a profile";

  static String m132(answer) => "from the card: ${answer}";

  static String m133(answer) => "in your own words: ${answer}";

  static String m134(count, total) => "${count} of ${total} rows";

  static String m135(n) => "The list takes at most ${n} items";

  static String m136(n) => "At most ${n} conditions";

  static String m137(op) => "${op} (does not suit this column)";

  static String m138(port) =>
      "Port ${port}: show it on the block. A wire into it replaces the value.";

  static String m139(site) =>
      "${site} dials out to it; it authorizes ${site} there.";

  static String m140(size) => "data_dir ${size}";

  static String m141(id) => "Deauthorize ${id}?";

  static String m142(flow) =>
      "The draft of “${flow}” replaces the version that runs now.";

  static String m143(who) => "deployed by ${who}";

  static String m144(name) => "Forget ${name}?";

  static String m145(method, when) => "${method} · ${when}";

  static String m146(user) =>
      "${user} can no longer unlock with it; it signs in with the password only. The record stays as removed by you until it is forgotten.";

  static String m147(name) => "Remove ${name}?";

  static String m148(n, where) =>
      "${Intl.plural(n, one: '1 gateway on ${where} · announced by DNS-SD', other: '${n} gateways on ${where} · announced by DNS-SD')}";

  static String m149(where) => "Looking on ${where}…";

  static String m150(where) => "No gateway answered on ${where} in 8 s";

  static String m151(n, range) =>
      "${Intl.plural(n, one: '1 gateway on ${range} · found by a range probe', other: '${n} gateways on ${range} · found by a range probe')}";

  static String m152(range, port) => "Probing ${range} on port ${port}…";

  static String m153(steps) =>
      "The task is done. Steps left out: ${steps}. Ask for them as a follow-up; its plan is approved on its own.";

  static String m154(device) =>
      "It runs on ${device}; the broker cannot start or stop it.";

  static String m155(n) =>
      "${Intl.plural(n, one: '1 copy', other: '${n} copies')}";

  static String m156(copy, item) => "${copy} · ${item}";

  static String m157(n) =>
      "${Intl.plural(n, one: 'Made once per item: 1 copy', other: 'Made once per item: ${n} copies')}";

  static String m158(n) =>
      "${Intl.plural(n, one: '1 wire names a copy that is not in the list', other: '${n} wires name a copy that is not in the list')}";

  static String m159(name) =>
      "${name} has a constant in this instance too: clear it first";

  static String m160(name) => "The block has no input ${name}";

  static String m161(name) =>
      "${name} is read-only: only the inside of the block sets it";

  static String m162(max) => "Longer than ${max} bytes";

  static String m163(mark) =>
      "Inside the block, write ${mark} as a whole segment of the path of an action or set block: each copy puts its item there.";

  static String m164(n, max) => "${n} items: at most ${max}";

  static String m165(copy) =>
      "This wire names copy ${copy}, which is not in the list";

  static String m166(id) => "Edit params of ${id}";

  static String m167(time) =>
      "The broker log around ${time} has the rest of the story.";

  static String m168(field) =>
      "Back in the form, the field ${field} is marked; correct it and send again.";

  static String m169(role, site) =>
      "Your role is ${role}. Nothing was changed on ${site}.";

  static String m170(call, key) => "${call} on ${key}";

  static String m171(type) => "studio · ${type}";

  static String m172(label, value) => "${label}: ${value}";

  static String m173(thing) => "deploy ${thing}";

  static String m174(thing) => "install ${thing}";

  static String m175(thing) => "list ${thing}";

  static String m176(thing) => "log in to ${thing}";

  static String m177(thing) => "open ${thing}";

  static String m178(thing) => "read ${thing}";

  static String m179(thing) => "remove ${thing}";

  static String m180(call, thing) => "run ${call} on ${thing}";

  static String m181(thing) => "save ${thing}";

  static String m182(thing) => "start ${thing}";

  static String m183(step) => "finish “${step}”";

  static String m184(thing) => "stop ${thing}";

  static String m185(thing) => "write ${thing}";

  static String m186(thing) => "Deploying ${thing}";

  static String m187(thing) => "Installing ${thing}";

  static String m188(thing) => "Listing ${thing}";

  static String m189(thing) => "Logging in to ${thing}";

  static String m190(thing) => "Opening ${thing}";

  static String m191(thing) => "Reading ${thing}";

  static String m192(thing) => "Removing ${thing}";

  static String m193(call, thing) => "${call} on ${thing}";

  static String m194(thing) => "Saving ${thing}";

  static String m195(thing) => "Starting ${thing}";

  static String m196(thing) => "Stopping ${thing}";

  static String m197(thing) => "Writing ${thing}";

  static String m198(offset, size) =>
      "The file ended at ${offset} of ${size} bytes.";

  static String m199(why) => "${why}. Nothing was sent.";

  static String m200(flow) =>
      "The definition of flow ${flow} is not one Studio reads.";

  static String m201(name) =>
      "The library block ${name} is not one Studio reads.";

  static String m202(platform) => "No device key on ${platform}.";

  static String m203(call) => "${call}";

  static String m204(name) => "No link runs the package ${name}.";

  static String m205(site) => "No answer from the broker at ${site}.";

  static String m206(status) =>
      "The broker answered ${status} and sent no message.";

  static String m207(status, message) => "${status}: ${message}";

  static String m208(task) =>
      "The record of task ${task} is not one Studio reads.";

  static String m209(id) => "device ${id}";

  static String m210(time) => "${time} (local)";

  static String m211(doing, site) => "${doing} failed on ${site}";

  static String m212(doing) => "${doing} failed";

  static String m213(site, what) => "${site} is busy, ${what} did not start";

  static String m214(thing) => "${thing} is not there anymore";

  static String m215(thing) => "History of ${thing} unavailable";

  static String m216(site) => "${site} did not answer";

  static String m217(thing) => "Reading ${thing} failed";

  static String m218(what) => "You can’t ${what}";

  static String m219(site) => "Live values from ${site} stopped";

  static String m220(what) => "Studio could not ${what}";

  static String m221(thing, call) => "${thing} does not support ${call}";

  static String m222(seconds) => "Try again in ${seconds} s";

  static String m223(what, field) =>
      "${what} The field ${field} does not read.";

  static String m224(user, role) => "${user} (${role})";

  static String m225(s) => "every ${s} s";

  static String m226(version) => "v${version}";

  static String m227(reason) =>
      "The unreadable file could not be moved aside: ${reason}";

  static String m228(name) =>
      "Fresh settings keep the unreadable file beside the new one as ${name}. You add your gateways and log in again.";

  static String m229(panel) => "Studio could not draw ${panel}";

  static String m230(panel) => "The ${panel} could not be drawn";

  static String m231(word, n) => "${word} ${n}";

  static String m232(when) => "first seen ${when}";

  static String m233(mode) =>
      "replaces this plan; with require_approval “${mode}” the new plan\'s write steps run without a person";

  static String m234(copy) => "Copy ${copy}";

  static String m235(copy, label) => "Copy ${copy} · ${label}";

  static String m236(v) => "v${v} deployed";

  static String m237(v) => "v${v} · error";

  static String m238(row) => "Row ${row}";

  static String m239(row, label) => "Row ${row} · ${label}";

  static String m240(n) => "Run ${n}";

  static String m241(done, total) => "${done} of ${total}";

  static String m242(n) => "${n} failed";

  static String m243(n) =>
      "${Intl.plural(n, one: '1 step', other: '${n} steps')}";

  static String m244(v) => "v${v} stopped";

  static String m245(v) => "Version ${v}";

  static String m246(site) => "Flows on ${site}";

  static String m247(count) => "${count} blocks";

  static String m248(label) => "Unpin “${label}” from block";

  static String m249(task, steps) =>
      "Do the steps that were left out of the plan of task ${task}: ${steps}.";

  static String m250(n) =>
      "${n} not noted: your rights had expired. They last 5 min after your last call on this task; the turn after a run does not renew them.";

  static String m251(n) => "${n} not noted: not a node key.";

  static String m252(n) => "${n} not noted: a task holds at most 12.";

  static String m253(n) =>
      "${n} not noted: outside what you or the agent may read.";

  static String m254(n) =>
      "${n} not noted: your rights were not known (the agent restarted, or the ask carried none).";

  static String m255(host, ms) => "${host} · answered in ${ms} ms";

  static String m256(host) => "No answer from ${host}";

  static String m257(key) => "Go to ${key}";

  static String m258(id) => "Grant access to ${id}";

  static String m259(site) =>
      "A node under wy/${site}/downstream, dataflows or storage. Write ${site} as it is: the broker puts its own name in.";

  static String m260(node) => "Tell it what you know about ${node}…";

  static String m261(days) => "raw kept ${days} d";

  static String m262(n) => "${n} series";

  static String m263(size) => "Historian ${size}";

  static String m264(id) => "Params history of ${id}";

  static String m265(status) =>
      "Reading the history failed: ${status}. Details in Problems.";

  static String m266(main, standby) => "${main} · standby ${standby}";

  static String m267(n) =>
      "${Intl.plural(n, one: '1 input', other: '${n} inputs')}";

  static String m268(name) =>
      "${name} reads nothing yet. Grant it Read on the nodes whose values go up.";

  static String m269(name, broker) => "${name} is installed on ${broker}.";

  static String m270(n) =>
      "${Intl.plural(n, zero: 'no instance in this flow', one: '1 instance in this flow', other: '${n} instances in this flow')} · a change here changes them all";

  static String m271(count) => "${count} keys copied";

  static String m272(lag) => "lag ${lag}";

  static String m273(time) => "last read ${time}";

  static String m274(n) =>
      "${Intl.plural(n, one: '1 link already', other: '${n} links already')}";

  static String m275(n) =>
      "${Intl.plural(n, one: '1 link', other: '${n} links')}";

  static String m276(site) =>
      "Started and watched by ${site}: built-in drivers and installed packages. You can stop, change, upgrade and remove them.";

  static String m277(site) => "Links on ${site}";

  static String m278(first, last) => "${first} and ${last}";

  static String m279(status) =>
      "Reading the list of children failed: ${status}. Details in Problems.";

  static String m280(first, last) => "${first} or ${last}";

  static String m281(n) =>
      "${Intl.plural(n, one: '1 change is waiting in Review and apply; it is kept.', other: '${n} changes are waiting in Review and apply; they are kept.')}";

  static String m282(reason) => "The gateway refused: ${reason}.";

  static String m283(label) => "Opening the sign-in page of ${label}…";

  static String m284(label) =>
      "Finish signing in with ${label} in your browser. Studio unlocks when the browser comes back.";

  static String m285(user, site, min) =>
      "${user} on ${site} · locked after ${min} min without use. Values and the tree stay hidden; links, flows and the session keep running.";

  static String m286(id) => "Log of ${id}";

  static String m287(name) => "${name} (a way this Studio does not know)";

  static String m288(n) =>
      "${Intl.plural(n, one: '1 instance uses it', other: '${n} instances use it')}";

  static String m289(n) => "library v${n}";

  static String m290(n) => "${n} used";

  static String m291(n) => "v${n}";

  static String m292(kind, count) => "${kind} · ${count} actions";

  static String m293(status) =>
      "Reading the description failed: ${status}. Details in Problems.";

  static String m294(n) =>
      "${Intl.plural(n, zero: 'Make a plan', one: 'Make a plan for 1 unit', other: 'Make a plan for ${n} units')}";

  static String m295(count) =>
      "${Intl.plural(count, one: '… 1 more byte', other: '… ${count} more bytes')}";

  static String m296(count) =>
      "${Intl.plural(count, one: '1 more line', other: '${count} more lines')}";

  static String m297(level, section) => "needs ${level} on ${section}";

  static String m298(user, site) =>
      "What the roles of ${user} reach on ${site}";

  static String m299(count) => "${count} selected";

  static String m300(level, path) => "needs ${level} on ${path}";

  static String m301(level, have) => "Needs ${level} · you have ${have}";

  static String m302(level) => "Needs ${level} · you have it";

  static String m303(action) => "This node has no ${action} action.";

  static String m304(param) => "The driver has no ${param} parameter.";

  static String m305(time) => "✓ Asked at ${time}";

  static String m306(site) =>
      "The administrators of ${site} see it in Access › Sign-in › Requests. Leave this open: Studio lets you in as soon as a role is given, or tells you if it is declined.";

  static String m307(admin) => "Declined by ${admin}";

  static String m308(site) =>
      "The administrators of ${site} gave you no role. Ask one of them why, then sign out.";

  static String m309(groups) => "groups: ${groups}";

  static String m310(site) =>
      "${site} did not answer several times in a row. Ask again to go on waiting; your request stays with the administrators.";

  static String m311(site) =>
      "You can ask the administrators of ${site} again.";

  static String m312(time) => "Asked at ${time}, and no answer in 7 days";

  static String m313(method) => "signed in with ${method}";

  static String m314(method, site) =>
      "${method} knows you, but none of your groups is mapped to a role on this gateway, and no one added one for you. Ask the administrators of ${site}; they choose the role.";

  static String m315(site) =>
      "This account has no role on this gateway. Ask the administrators of ${site}; they choose the role.";

  static String m316(site) => "You have no role on ${site} yet";

  static String m317(site) => "Nothing on ${site} is open to you until then.";

  static String m318(site) => "none: ${site} is the top";

  static String m319(site) => "signed by the ${site} CA (known)";

  static String m320(site) => "certificate of the ${site} CA, pinned";

  static String m321(version) => "wyrmd ${version}";

  static String m322(name) => "Open the history of ${name}";

  static String m323(site) => "Explorer shows wy/${site}.";

  static String m324(node) => "Open ${node} in Explorer";

  static String m325(id) => "Open tasks/${id}";

  static String m326(site) => "Opening the tree of ${site}…";

  static String m327(level, path) => "${level} on ${path}";

  static String m328(action, name) => "Run “${action}” on ${name}?";

  static String m329(time) => "sent ${time}";

  static String m330(count) => "Upstreams · ${count}";

  static String m331(count) => "${count} waiting";

  static String m332(name) => "package ${name}";

  static String m333(n) =>
      "${Intl.plural(n, one: '1 case', other: '${n} cases')}";

  static String m334(n) =>
      "${Intl.plural(n, zero: 'no parameters', one: '1 parameter', other: '${n} parameters')}";

  static String m335(rev) => "Parameters (revision ${rev}, JSON)";

  static String m336(detail) => "Not JSON: ${detail}";

  static String m337(n) =>
      "${n} keys are attached, the most one ask takes. Remove one first.";

  static String m338(site) =>
      "Add a node of ${site} as @ chip: filter, or type its key";

  static String m339(key) => "${key} is outside what the agent may read";

  static String m340(key) => "Attach ${key}";

  static String m341(site) => "${site} · picked from this network";

  static String m342(site) =>
      "${site} · picked from this network · standby filled in";

  static String m343(now, atRun) =>
      "awaiting approval · ${now} checked now, ${atRun} when it runs";

  static String m344(n) => "needs step ${n}";

  static String m345(path) => "Saved ${path}. Run it with wyrm-agent run.";

  static String m346(steps) =>
      "Secret arguments are not in the file: ${steps}. Add them before you run it.";

  static String m347(n, names) => "step ${n}: ${names}";

  static String m348(s) => "${s} s";

  static String m349(n) =>
      "${Intl.plural(n, one: 'Plan · 1 step', other: 'Plan · ${n} steps')}";

  static String m350(s) => "timeout ${s} s";

  static String m351(n) =>
      "${Intl.plural(n, one: '1 point', other: '${n} points')}";

  static String m352(n) =>
      "${Intl.plural(n, one: '1 port', other: '${n} ports')}";

  static String m353(step) => "${step} · later";

  static String m354(site) => "Reading the tree of ${site}";

  static String m355(message) => "The draft does not run: ${message}";

  static String m356(reason) =>
      "Not offered: /api/info did not answer (${reason}).";

  static String m357(version) =>
      "Not offered: this gateway needs Studio ${version} or newer.";

  static String m358(count) =>
      "${Intl.plural(count, one: '1 problem', other: '${count} problems')}";

  static String m359(name) => "${name} is installed";

  static String m360(name) => "Installing ${name}…";

  static String m361(sites) => "reaches ${sites}";

  static String m362(status) =>
      "Reading the value failed: ${status}. Details in Problems.";

  static String m363(site) => "The recorded points you may read on ${site}";

  static String m364(n) => "Recorded points · ${n}";

  static String m365(field) =>
      "This broker cannot bind ${field} (its flow engine is older than ADR 0040)";

  static String m366(field) => "${field} takes no input: type its value";

  static String m367(from, to) => "${from} does not fit ${to}";

  static String m368(cn) => "Reject ${cn}?";

  static String m369(n) =>
      "${Intl.plural(n, one: 'relays 1 site', other: 'relays ${n} sites')}";

  static String m370(id) => "Remove ${id}?";

  static String m371(name) => "Remove ${name}?";

  static String m372(id) =>
      "This plan was replaced by tasks/${id} and cannot be approved. Approve the plan of that task instead.";

  static String m373(action) => "Result · ${action}";

  static String m374(what) => "returns ${what}";

  static String m375(audit) =>
      "Each write is checked by the link and recorded in ${audit}. A value shows only after it is read back.";

  static String m376(rev) => "Revision ${rev}";

  static String m377(rev) => "Revision ${rev} · in use";

  static String m378(n) => "${n} MiB";

  static String m379(n) => "${n} ms";

  static String m380(path) => "on ${path}";

  static String m381(site, user, role, level) =>
      "Site ${site} · applied with your rights: ${user}, ${role} (${level})";

  static String m382(role, site) => "${role} on ${site}";

  static String m383(rev) => "Roll back to revision ${rev}?";

  static String m384(count) => "of ${count}";

  static String m385(n) =>
      "${Intl.plural(n, one: '1 row', other: '${n} rows')}";

  static String m386(key) => "The key “${key}” is used by another field";

  static String m387(site, broker) => "From ${site} · wyrmd ${broker}";

  static String m388(when, n, sealed) =>
      "Made ${when} · sections: ${n} · secrets: ${sealed}";

  static String m389(fresh, exists) =>
      "Links: ${fresh} new, ${exists} exist here";

  static String m390(site) => "A backup of another site: ${site}";

  static String m391(files) => "Replace the site\'s keys: ${files}";

  static String m392(site) => "${site} restarts and applies the backup";

  static String m393(site) => "Restore ${site} from a backup";

  static String m394(done, size) => "Uploading: ${done} of ${size}";

  static String m395(user) =>
      "Runs as ${user}. Nothing else in the tree changes unless the result is used.";

  static String m396(s) => "all steps passed · ${s} s";

  static String m397(steps) => "done · steps left out: ${steps}";

  static String m398(steps) =>
      "stopped · steps ${steps} changed something and stay done";

  static String m399(n) =>
      "stopped · step ${n} changed something and stays done";

  static String m400(n, of) => "Run · step ${n} of ${of}";

  static String m401(of) => "Run · ${of} steps";

  static String m402(site) => "Runs on ${site}";

  static String m403(action) => "Save the answer of ${action}";

  static String m404(task) => "Save the plan of ${task}";

  static String m405(name) => "${name}";

  static String m406(date) => "added ${date}";

  static String m407(site) =>
      "Set by ${site} (gateway.devices.step_up: config); you cannot turn it off here.";

  static String m408(site) =>
      "${site} does not ask for it (gateway.devices.step_up: none); only the gateway can turn it on.";

  static String m409(site) => "Your devices on ${site}";

  static String m410(n) =>
      "${Intl.plural(n, zero: 'password due today', one: 'password due in 1 day', other: 'password due in ${n} days')}";

  static String m411(site, max) =>
      "Hides the tree and values; the session and Review and apply are kept. ${site} allows at most ${max} min.";

  static String m412(n) => "${n} min";

  static String m413(device) => "On ${device}";

  static String m414(site) =>
      "${site} asks for your password before a new key.";

  static String m415(site, state, max, again, confirm) =>
      "${site}’s policy: devices ${state} · up to ${max} · ${again}${confirm}. An administrator sees and removes devices in Access › Users.";

  static String m416(days) =>
      "password ${Intl.plural(days, one: 'every day', other: 'every ${days} days')}";

  static String m417(label, days) =>
      "sign-in with ${label} ${Intl.plural(days, one: 'every day', other: 'every ${days} days')}";

  static String m418(label) =>
      "a fresh sign-in with ${label} from time to time";

  static String m419(admin) => "removed by ${admin}";

  static String m420(user) =>
      "Every session and every device of ${user} ends, this one too.";

  static String m421(store, date, device) =>
      "A key in ${store}, added ${date}. Off removes the key here and ${device} from your devices.";

  static String m422(store) =>
      "Off: Studio asks for the password here. On makes a key in ${store}.";

  static String m423(s) => "${s} s";

  static String m424(level) => "Log level ${level}";

  static String m425(site) =>
      "An administrator of ${site} turned this account off.";

  static String m426(site) =>
      "The gateway checks who someone is; the roles decide what they may do. Secrets stay sealed on ${site} and are never shown again. Every change here is config and goes to the audit.";

  static String m427(value, count) => "${value} (${count} more left out)";

  static String m428(name) => "Remove the attribute ${name}?";

  static String m429(name, from) => "${name} ← ${from}";

  static String m430(type) => "${type} · Remove";

  static String m431(count, source) => "${count} mapped · from ${source}";

  static String m432(time) => "checked again ${time}";

  static String m433(name, groups) => "name: ${name} · groups: ${groups}";

  static String m434(label) => "Continue with ${label}";

  static String m435(site) =>
      "${site} could not reach the directory. Your password was not checked.";

  static String m436(site, seconds) =>
      "${site} could not reach the directory in ${seconds} s. Your password was not checked.";

  static String m437(label) => "The ${label} directory does not answer";

  static String m438(label) => "${label} directory";

  static String m439(time, n) => "discovery read ${time} · ${n} signing keys";

  static String m440(role) => "Remove ${role}";

  static String m441(groups) => "groups ${groups}";

  static String m442(role, by, date, end) =>
      "${role} · by ${by}, ${date} · ${end}";

  static String m443(site) =>
      "An account that an administrator of ${site} made on this gateway.";

  static String m444(site) =>
      "Only administrators of ${site} have local accounts (sign-in: local admins only). Use it when the company sign-in cannot be reached.";

  static String m445(site, label) => "${site} cannot reach ${label}.";

  static String m446(time) => "last sign-in ${time}";

  static String m447(directory, site) =>
      "${directory} answers on the plant network. A browser sign-in alone would lock everyone out when ${site} has no internet.";

  static String m448(site) =>
      "Only administrators of ${site} log in with a local account here.";

  static String m449(group) => "Change the role of ${group}";

  static String m450(group, role) => "${group} → ${role}";

  static String m451(name, site) =>
      "${name} is already a local account on ${site}. Ask an administrator.";

  static String m452(count, labels) =>
      "${Intl.plural(count, one: '${labels} needs a newer WYRM Studio.', other: '${labels} need a newer WYRM Studio.')}";

  static String m453(methods) => "sign-in: ${methods}";

  static String m454(text) => "“${text}”";

  static String m455(hours, days) =>
      "every ${hours} h · sign in again ${Intl.plural(days, one: 'every day', other: 'every ${days} days')}";

  static String m456(label) => "Remove ${label}?";

  static String m457(by) => "Declined by ${by} · they were told";

  static String m458(role, end, by) =>
      "✓ Given ${role} (${end}) by ${by} · they are in";

  static String m459(n) => "Access requests · ${n}";

  static String m460(date) => "set ${date}";

  static String m461(name) => "Sign ${name} out everywhere?";

  static String m462(site) => "${site} did not answer. Try again.";

  static String m463(site, label) =>
      "${site} did not accept the answer of ${label}. Try again, or ask an administrator.";

  static String m464(step, ms) => "${step} · ${ms} ms";

  static String m465(label) => "Test of ${label}";

  static String m466(ok, all) =>
      "${ok} of ${all} checked · finish with a real sign-in";

  static String m467(seconds, days) =>
      "${seconds} s per server · sign in again ${Intl.plural(days, one: 'every day', other: 'every ${days} days')}";

  static String m468(label) => "Turn ${label} off?";

  static String m469(date) => "until ${date}";

  static String m470(ways) => "Use ${ways}.";

  static String m471(label) => "${label} user";

  static String m472(label, site) =>
      "${label} accepted you · back on ${site}’s gateway";

  static String m473(label) =>
      "Waiting for ${label} (password, MFA as your company asks)…";

  static String m474(site) =>
      "Studio never sees your company password. The browser comes back to ${site}’s gateway, and the gateway hands Studio a one-time code for this login only.";

  static String m475(label) => "Opened ${label} in your browser";

  static String m476(site) => "Studio gets its session from ${site}";

  static String m477(label) => "your ${label} password below";

  static String m478(name, roles) => "${name} would get ${roles}";

  static String m479(site) => "Sites around ${site}";

  static String m480(site) =>
      "What ${site} connects to and what connects to it: brokers above and below, the outputs its data leaves by, and devices whose links run outside any broker.";

  static String m481(count) =>
      "${Intl.plural(count, one: '1 byte', other: '${count} bytes')}";

  static String m482(count) =>
      "${Intl.plural(count, one: '1 char', other: '${count} chars')}";

  static String m483(count) =>
      "${Intl.plural(count, one: '1 column', other: '${count} columns')}";

  static String m484(count) =>
      "${Intl.plural(count, one: '1 item', other: '${count} items')}";

  static String m485(count) =>
      "${Intl.plural(count, one: '1 key', other: '${count} keys')}";

  static String m486(count) =>
      "${Intl.plural(count, one: '1 line', other: '${count} lines')}";

  static String m487(count) =>
      "${Intl.plural(count, one: '1 row', other: '${count} rows')}";

  static String m488(count) =>
      "${Intl.plural(count, zero: 'No staged changes', one: '1 staged change', other: '${count} staged changes')}";

  static String m489(was) => "staged · was ${was}";

  static String m490(site, ago) =>
      "${site} does not answer. Shown: the last it answered, ${ago}.";

  static String m491(site) =>
      "${site} does not answer. Shown: the last it answered.";

  static String m492(site, ago) =>
      "Shown: the answers of ${site} kept ${ago}. Reading them again…";

  static String m493(host) => "Standby: ${host}";

  static String m494(n, total) => "Step ${n} of ${total}";

  static String m495(host) => "Reaching ${host}";

  static String m496(n) => "skipped: needs step ${n}";

  static String m497(name) => "add user ${name}";

  static String m498(op, field, to) => "${op} ${field} = ${to}";

  static String m499(name) => "Confirm with ${name}";

  static String m500(name, site, device) =>
      "${name} signs this one request: ${site} gets a proof bound to these changes, and stays confirmed on ${device} for 5 minutes.";

  static String m501(name) => "disable user ${name}";

  static String m502(name) => "enable user ${name}";

  static String m503(site) =>
      "${site} did not take the confirmation: the key no longer opens";

  static String m504(n, site) =>
      "${Intl.plural(n, one: 'Apply 1 change on ${site}.', other: 'Apply ${n} changes on ${site}.')} ${site} asks for a fresh confirmation before config changes.";

  static String m505(site) =>
      "Enter your password: ${site} stays confirmed for 5 minutes.";

  static String m506(site, reason) =>
      "${site} did not take the confirmation: ${reason}";

  static String m507(name) => "remove user ${name}";

  static String m508(name) => "set ${name}";

  static String m509(name) => "set password of ${name}";

  static String m510(name) => "set roles of ${name}";

  static String m511(name) =>
      "${name} did not confirm. Try again or use the password.";

  static String m512(name) => "Waiting for ${name}…";

  static String m513(n) => "Stopped at step ${n}";

  static String m514(n, code) => "Stopped at step ${n} · ${code}";

  static String m515(why) =>
      "${why}\nWhat was done before it stays done; nothing is reversed by itself.";

  static String m516(version, os) => "${version} (${os})";

  static String m517(version, language) => "Studio ${version} · ${language}";

  static String m518(n) => "ACL denials grew by ${n}";

  static String m519(from) =>
      "acl_denied was ${from} when this screen was last shown";

  static String m520(n) => "Standby is ${n} records behind";

  static String m521(n) => "Forks moved aside after a split: ${n}";

  static String m522(site) => "${site} waits for Authorize";

  static String m523(n) => "A downstream broker that relays sites: ${n}";

  static String m524(id) => "sys/links/${id}/state is failed; its log says why";

  static String m525(id) => "${id} failed";

  static String m526(name) =>
      "${name} waits in quarantine, not read by this Studio";

  static String m527(cn) => "${cn} waits in quarantine";

  static String m528(cn) => "Unknown certificate CN ${cn}";

  static String m529(cn, t) => "Unknown certificate CN ${cn} since ${t}";

  static String m530(n) =>
      "${Intl.plural(n, one: '${n} person asks for access', other: '${n} people ask for access')}";

  static String m531(size) =>
      "Everything the broker owns is in its `data_dir` (here ${size}). Studio does not take backups: they hold the site\'s keys and are made on the host. The steps, ready to copy:";

  static String m532(n) =>
      "Sets of records moved aside after both brokers were active (a healed split): ${n}. The audit record `standby_forked` says which.";

  static String m533(n) =>
      "${n} registry records are not on the standby yet: a takeover now would lose them.";

  static String m534(n) => "Clear disconnected links (${n})…";

  static String m535(ids) =>
      "${ids}\n\nTheir ids are retired and cannot be used again.";

  static String m536(n) => "Clear ${n} disconnected links…";

  static String m537(ids) => "Removed: ${ids}";

  static String m538(title) => "Copy: ${title}";

  static String m539(url) => "Link to the guide copied: ${url}";

  static String m540(id) => "link: ${id}";

  static String m541(n) => "Lines copied: ${n}";

  static String m542(detail) => "The answer is not a log (${detail}).";

  static String m543(path) => "Saved ${path}";

  static String m544(n) =>
      "${n} lines from the broker\'s ring · newest first · `sys/~act/get_log`";

  static String m545(n, m, time) =>
      "${n} of ${m} lines within 2 min of ${time} UTC · newest first · `sys/~act/get_log`";

  static String m546(t) => "started ${t}";

  static String m547(n) => "Needs a look · ${n}";

  static String m548(m, time) =>
      "None of the newest ${m} lines is within 2 min of ${time} UTC. Ask for more lines, or clear the time.";

  static String m549(standby) =>
      "2. In `wyrmd.json5` on both hosts: `${standby}` and `peers.listen`; a lease `arbiter` on a third host is recommended.";

  static String m550(t) => "${t} · now";

  static String m551(n) => "of ${n}";

  static String m552(name) =>
      "File ${name}. A .cbor file is sent as it is; a JSON file is encoded first.";

  static String m553(name) => "Profile ${name} put";

  static String m554(name) => "Profile ${name} removed";

  static String m555(reason) =>
      "This broker does not list its profiles through the gateway (${reason}). You can still put one; it is then served at pub/<name>.";

  static String m556(name) => "Remove profile ${name}";

  static String m557(name) =>
      "The broker stops serving pub/${name} and records it in the audit journal (profile_remove).";

  static String m558(cn) => "external · CN ${cn}";

  static String m559(size) => "history ${size} · open History";

  static String m560(id) => "${id} failed · open Links";

  static String m561(site) => "${site} · open Sites";

  static String m562(cn) => "${cn} waits · open Quarantine";

  static String m563(measure, from, to) =>
      "${measure} in and out per second from ${from} to ${to}";

  static String m564(shown, total) => "${shown} of ${total} rows";

  static String m565(up) => "downstream of ${up}";

  static String m566(level) => "needs ${level}";

  static String m567(who) => "by ${who}";

  static String m568(n) => "failed at step ${n}";

  static String m569(agent) => "Each task is a node: ${agent}/tasks/<id>";

  static String m570(id) => "replaced by ${id}";

  static String m571(who, op, key) => "${who} · ${op} ${key}";

  static String m572(point, range) => "${point} · last ${range}";

  static String m573(site) => "TLS · certificate of the ${site} CA";

  static String m574(site) => "TLS · ${site} CA, not trusted yet";

  static String m575(site) => "TLS · ${site} CA, pinned on this computer";

  static String m576(seconds) => "hides in ${seconds} s";

  static String m577(site) => "stays until ${site} is back";

  static String m578(used, budget) => "${used} of ${budget} tokens";

  static String m579(site) => "Tree · ${site}";

  static String m580(step) => "${step} avg";

  static String m581(rollup, from, to) => "${rollup} · ${from}–${to}";

  static String m582(at, delta, key, over) =>
      "Δ from A (${at}): ${delta} ${key} over ${over}";

  static String m583(what, range) =>
      "${what}, ${range}. Use the window below to choose the range.";

  static String m584(h, m) => "${h} h ${m} min";

  static String m585(key) => "You may not read ${key}";

  static String m586(t) => "A · ${t}";

  static String m587(min, max) => "min ${min} · max ${max}";

  static String m588(m) => "${m} min";

  static String m589(point) => "Trend ${point}";

  static String m590(t) => "raw · ${t}";

  static String m591(s) => "${s} s";

  static String m592(name) => "Show or hide ${name}";

  static String m593(n) => "${n} d";

  static String m594(n) => "${n} h";

  static String m595(n) => "${n} min";

  static String m596(site) => "It matches · trust ${site}";

  static String m597(host) =>
      "The gateway’s certificate is not signed by this CA, or does not name ${host}. Nothing was trusted.";

  static String m598(site) => "First time on ${site} · check its certificate";

  static String m599(command) =>
      "On the broker: System › Gateway › Certificate code, or ${command} on its host.";

  static String m600(site) =>
      "${site}’s gateway uses its own CA, which this computer does not know. Compare the code with the one on the broker before you trust it; anyone on this network can announce a name.";

  static String m601(unit) => "unit ${unit}";

  static String m602(name) => "${name} did not open the key";

  static String m603(device) =>
      "The faces on ${device} changed, so the key Studio kept no longer opens. Someone with the new face cannot sign in as you.";

  static String m604(device) =>
      "The fingerprints on ${device} changed, so the key Studio kept no longer opens. Someone with the new finger cannot sign in as you.";

  static String m605(name) => "${name} was turned off for this account";

  static String m606(site) => "Checking the key with ${site}…";

  static String m607(site) => "confirm changes on ${site}";

  static String m608(site, label, days) =>
      "${site} asks for a sign-in with ${label} ${Intl.plural(days, one: 'every day', other: 'every ${days} days')}";

  static String m609(site, label) =>
      "${site} asks for a fresh sign-in with ${label}";

  static String m610(days, label, name) =>
      "It was ${Intl.plural(days, one: '${days} day', other: '${days} days')} since the last sign-in with ${label} here. Log in with the password; ${name} works again after this login.";

  static String m611(label, site, name) =>
      "${label} sets how often ${site} asks for it. Log in with the password; ${name} works again after this login.";

  static String m612(name) => "${name} works again after this login.";

  static String m613(site) => "${site} asks for a fresh sign-in";

  static String m614(days, label, name) =>
      "It was ${Intl.plural(days, one: '${days} day', other: '${days} days')} since the last sign-in with ${label} here. ${name} works again after the sign-in.";

  static String m615(label, site, name) =>
      "${label} sets how often ${site} asks for it. ${name} works again after the sign-in.";

  static String m616(days, name) =>
      "It was ${Intl.plural(days, one: '${days} day', other: '${days} days')} since the last password here. ${name} works again after this login.";

  static String m617(site, days) =>
      "${site} asks for the password ${Intl.plural(days, one: 'every day', other: 'every ${days} days')}";

  static String m618(site, user) => "turn on unlocking ${site} as ${user}";

  static String m619(site) =>
      "${site} asks for a fresh sign-in from time to time.";

  static String m620(site, days) =>
      "${site} asks for the password ${Intl.plural(days, one: 'once a day', other: 'once every ${days} days')}.";

  static String m621(site, label, days) =>
      "${site} asks for a sign-in with ${label} ${Intl.plural(days, one: 'once a day', other: 'once every ${days} days')}.";

  static String m622(site, label) =>
      "${site} asks for a fresh sign-in with ${label} from time to time.";

  static String m623(site) =>
      "Works with ${site}. Other gateways ask for their own.";

  static String m624(site, standby) =>
      "Works with ${site} and its standby ${standby}. Other gateways ask for their own.";

  static String m625(user, site, store) =>
      "One key for ${user} on ${site}, made inside ${store}. It never leaves it; Studio never keeps your password.";

  static String m626(label, name) =>
      "Sign in with ${label}. ${name} stays on for the next time.";

  static String m627(name) =>
      "Log in with the password. ${name} stays on for the next time.";

  static String m628(store, date) => "Key in ${store} · added ${date}";

  static String m629(name, when) => "${name} · ${when}";

  static String m630(name) => "${name} did not match 3 times";

  static String m631(site) => "to ${site}’s gateway.";

  static String m632(label) =>
      "An administrator turned devices off on this gateway. Studio removed its key; sign in with ${label}.";

  static String m633(site) =>
      "${site} no longer allows unlocking with biometrics";

  static String m634(name) => "${name} could not be turned on";

  static String m635(site, user, role) =>
      "Logged in to ${site} as ${user} · ${role}";

  static String m636(name, site, device) =>
      "Instead of the password, ${name} opens a key that proves to ${site} it is you on ${device}.";

  static String m637(name) => "Unlock with ${name} next time?";

  static String m638(user) => "Password for ${user}";

  static String m639(host) => "${host} + standby";

  static String m640(site, max) =>
      "${site} allows it: biometric devices on, up to ${max} per user (gateway.devices). You can turn it off in the account menu › Security.";

  static String m641(site, user) => "sign in to ${site} as ${user}";

  static String m642(name) => "Turn ${name} on again after I log in";

  static String m643(device, label, name) =>
      "An administrator removed ${device} from your devices. Sign in with ${label}; you can turn ${name} on again after.";

  static String m644(device, name) =>
      "An administrator removed ${device} from your devices. Log in with the password; you can turn ${name} on again after.";

  static String m645(role, site) => "· ${role} on ${site}";

  static String m646(site) => "Unlock to open the tree of ${site}.";

  static String m647(device, label, name) =>
      "The gateway has no record of ${device} any more. Sign in with ${label}; you can turn ${name} on again after.";

  static String m648(device, name) =>
      "The gateway has no record of ${device} any more. Log in with the password; you can turn ${name} on again after.";

  static String m649(site) => "${site} does not know this key";

  static String m650(name) => "Use ${name}";

  static String m651(label) => "Sign in with ${label} instead";

  static String m652(last, method) => "${last} · via ${method}";

  static String m653(method) => "via ${method}";

  static String m654(name) => "Unlock with ${name}";

  static String m655(d) => "up ${d}";

  static String m656(n) => "Update links: ${n}";

  static String m657(version) => "${version} stays, a link did not answer";

  static String m658(package) =>
      "Bring a zip of the package ${package} with a higher version. The broker checks it as any install and updates every link of the package.";

  static String m659(links) => "Hot start, no restart: ${links}";

  static String m660(version, when) =>
      "${version} stays installed until ${when}. A restore point is sealed for this broker and stays on it.";

  static String m661(n) => "links: ${n}";

  static String m662(n, links) => "Links that restart (${n}): ${links}";

  static String m663(link) => "Open ${link}";

  static String m664(link) => "${link} · before a restore from a backup";

  static String m665(link, version) => "${link} · ${version} · before update";

  static String m666(version, links) =>
      "These links stop and start on ${version}: ${links}. The broker puts their private data back to the restore point of the update when the update changed the store format or did not end well; after an update that ended well they keep the data they have. After it no version is kept: there is no second rollback.";

  static String m667(package, version) => "Roll back ${package} to ${version}?";

  static String m668(version) => "Roll back to ${version}…";

  static String m669(version) => "Rolled back to ${version}";

  static String m670(version) => "The links run ${version}";

  static String m671(links) => "${links}: back with all their nodes.";

  static String m672(state) =>
      "It changes the store format (from state ${state})";

  static String m673(state) => "Store format: same (state ${state})";

  static String m674(back, gone) =>
      "declared again: ${back} · not back yet or gone: ${gone}";

  static String m675(n) => "Custom package · links that run it: ${n}";

  static String m676(n) =>
      "Package of the repository · links that run it: ${n}";

  static String m677(package, from, to) => "Update ${package} ${from} → ${to}";

  static String m678(package, from) => "Update ${package} ${from} from a file";

  static String m679(package) => "${package} updated";

  static String m680(package) => "${package} update rolled back";

  static String m681(result) => "The broker ended it as “${result}”";

  static String m682(package) => "Updating ${package}";

  static String m683(package) => "Versions of ${package}";

  static String m684(version) => "What is new in ${version}";

  static String m685(site, upstream) =>
      "${site} takes no config changes from ${upstream}: turn on allow_config of upstream ${upstream} on ${site} (sys/upstream), or install through the gateway of ${site}";

  static String m686(source) =>
      "A company account: its roles come from its groups in ${source} at every sign-in, and it has no password here. Roles by hand are given and taken in Access › Sign-in.";

  static String m687(v) => "Version ${v} · deployed";

  static String m688(site) => "via ${site}";

  static String m689(n) => "${n} col";

  static String m690(param) => "One item per ${param}";

  static String m691(param) => "one per ${param}";

  static String m692(n) =>
      "${Intl.plural(n, zero: 'no elements', one: '1 element', other: '${n} elements')}";

  static String m693(name, node) => "${name}: a child of ${node}";

  static String m694(n) =>
      "${Intl.plural(n, one: '1 row', other: '${n} rows')}";

  static String m695(n) => "Rule ${n}: when";

  static String m696(site) => "live · ${site}";

  static String m697(delimiter, header) =>
      "Read as the block reads it: delimiter ${delimiter}, ${header}";

  static String m698(keys) => "${keys} saves · Esc cancels";

  static String m699(keys) => "${keys} saves · Esc discards the changes";

  static String m700(fingerprint) =>
      "Other computers open the views over HTTPS. Studio\'s certificate is its own, so a browser warns once: compare the SHA-256 fingerprint it shows with ${fingerprint}";

  static String m701(address) =>
      "Studio serves published views at ${address} while it runs.";

  static String m702(port) => "Shared views use the port ${port}.";

  static String m703(roles) =>
      "admins only (it named the roles ${roles}; pick groups in Details…)";

  static String m704(n) => "${n} active";

  static String m705(who, when) => "${who} · ${when}";

  static String m706(action, key) => "Run ${action} on ${key}?";

  static String m707(value, key) => "Write ${value} to ${key}?";

  static String m708(n) => "v${n} · draft changed";

  static String m709(id) => "Its id will be ${id}";

  static String m710(roles) =>
      "This view was limited to the roles ${roles}. Views now open by company groups, so until you save it opens for admins only. Name groups here; saved with none, everyone who logs in may open it.";

  static String m711(n) =>
      "${Intl.plural(n, zero: 'no pages', one: '1 page', other: '${n} pages')}";

  static String m712(n) => "v${n} published";

  static String m713(name) =>
      "${name} with its draft and every version is removed from this computer. This cannot be undone.";

  static String m714(page) => "There is no page ${page} to open.";

  static String m715(action, key) => "Ran ${action} on ${key}";

  static String m716(action, key, answer) =>
      "Ran ${action} on ${key}: ${answer}";

  static String m717(value, key) => "Wrote ${value} to ${key}";

  static String m718(port) =>
      "On, but not served: another program uses the port ${port}.";

  static String m719(part) => "${part} is not in the catalog";

  static String m720(n, who, when) => "v${n} · ${who} · ${when}";

  static String m721(n) => "v${n} withdrawn";

  static String m722(n, who) => "${n} waiting to be let in: ${who}";

  static String m723(value) => "was ${value}";

  static String m724(n) => "Watch groups · ${n}";

  static String m725(mode) =>
      "With require_approval “${mode}”, the plan of a pick runs its write steps without a person. The tag is the assistant\'s guess, not a check. Read a tile before you pick it.";

  static String m726(role, by, end) => "${role} given by ${by} (${end})";

  static String m727(roles, method) => "${roles} from your groups in ${method}";

  static String m728(user) => "Welcome, ${user}";

  static String m729(value) => "would run on ${value}";

  static String m730(value) => "would send ${value}";

  static String m731(value) => "would write ${value}";

  static String m732(level) => "Turning this on needs ${level} level";

  static String m733(site) => "wyrmd on ${site}";

  final messages = _notInlinedMessages(_notInlinedMessages);
  static Map<String, Function> _notInlinedMessages(_) => <String, Function>{
    "_locale": MessageLookupByLibrary.simpleMessage("en"),
    "aCustomPackage": MessageLookupByLibrary.simpleMessage("A custom package"),
    "acceptFirst": MessageLookupByLibrary.simpleMessage(
      "Accept the requested rights first.",
    ),
    "acceptRequestedRights": MessageLookupByLibrary.simpleMessage(
      "Accept requested rights",
    ),
    "accepted": MessageLookupByLibrary.simpleMessage("accepted"),
    "accessOn": m0,
    "accessSubtitle": MessageLookupByLibrary.simpleMessage(
      "Who may log in to this gateway, what each role may reach, and what was done.",
    ),
    "actBackUp": MessageLookupByLibrary.simpleMessage("Back up…"),
    "actBackUpNote": MessageLookupByLibrary.simpleMessage(
      "One file with its settings, private data and package; restore it here or on another broker.",
    ),
    "actComesWithWyrmd": MessageLookupByLibrary.simpleMessage(
      "Comes with wyrmd",
    ),
    "actComesWithWyrmdNote": MessageLookupByLibrary.simpleMessage(
      "A built-in driver updates with the broker.",
    ),
    "actDeauthorize": MessageLookupByLibrary.simpleMessage("Deauthorize"),
    "actDeauthorizeNote": MessageLookupByLibrary.simpleMessage(
      "Block it now: its rights are cut and its next connection waits in quarantine. Its tree stays.",
    ),
    "actEditParams": MessageLookupByLibrary.simpleMessage("Edit params"),
    "actEditParamsNote": MessageLookupByLibrary.simpleMessage(
      "Link-wide parameters. Saved as a new revision.",
    ),
    "actGrant": MessageLookupByLibrary.simpleMessage("Grant access"),
    "actGrantNote": MessageLookupByLibrary.simpleMessage(
      "Read or write outside its own branch.",
    ),
    "actGrants": MessageLookupByLibrary.simpleMessage("Grants"),
    "actGrantsNote": MessageLookupByLibrary.simpleMessage(
      "Only its own branch. Add read or write elsewhere.",
    ),
    "actParamsHistory": MessageLookupByLibrary.simpleMessage("Params history"),
    "actParamsHistoryNote": MessageLookupByLibrary.simpleMessage(
      "The revisions of its parameters; roll back to any.",
    ),
    "actRemoveForGood": MessageLookupByLibrary.simpleMessage("Remove for good"),
    "actRemoveForGoodNote": MessageLookupByLibrary.simpleMessage(
      "Retire the id: this certificate never gets rights again. A new device needs a new certificate.",
    ),
    "actRemoveLink": MessageLookupByLibrary.simpleMessage("Remove link"),
    "actRemoveLinkNote": MessageLookupByLibrary.simpleMessage(
      "Stops it and deletes its tree.",
    ),
    "actSecrets": MessageLookupByLibrary.simpleMessage("Secrets"),
    "actSecretsNote": MessageLookupByLibrary.simpleMessage(
      "Passwords and keys, sealed; never shown again.",
    ),
    "actStart": MessageLookupByLibrary.simpleMessage("Start"),
    "actStartNote": MessageLookupByLibrary.simpleMessage(
      "Run it again with its last parameters.",
    ),
    "actStartStopRestart": MessageLookupByLibrary.simpleMessage(
      "Start, stop, restart",
    ),
    "actStop": MessageLookupByLibrary.simpleMessage("Stop"),
    "actStopNote": MessageLookupByLibrary.simpleMessage(
      "Stays installed; its points go bad until you start it.",
    ),
    "actUpdateFromFile": MessageLookupByLibrary.simpleMessage(
      "Update from file…",
    ),
    "actUpdateFromFileNote": MessageLookupByLibrary.simpleMessage(
      "A custom package: bring a newer archive of it.",
    ),
    "actUpdateTo": m1,
    "actUpdateToNote": MessageLookupByLibrary.simpleMessage(
      "A newer version of its package is in the repository. Review what changes first.",
    ),
    "actUpgrade": MessageLookupByLibrary.simpleMessage("Upgrade"),
    "actUpgradeNote": MessageLookupByLibrary.simpleMessage(
      "Install a newer version of its package.",
    ),
    "actUpgradeParamsLog": MessageLookupByLibrary.simpleMessage(
      "Upgrade, params, log",
    ),
    "actVersions": MessageLookupByLibrary.simpleMessage(
      "Versions and restore points",
    ),
    "actVersionsNote": MessageLookupByLibrary.simpleMessage(
      "The last update, the restore points of this link, roll back to the kept version.",
    ),
    "actViewLog": MessageLookupByLibrary.simpleMessage("View log"),
    "actViewLogNote": MessageLookupByLibrary.simpleMessage(
      "Its last lines and its own log level.",
    ),
    "actionAnswered": m2,
    "actionDeclined": m3,
    "actionInputs": m4,
    "addALink": MessageLookupByLibrary.simpleMessage("Add a link"),
    "addAgent": MessageLookupByLibrary.simpleMessage("Add the agent link"),
    "addAnother": MessageLookupByLibrary.simpleMessage("Add another"),
    "addFromExplorer": MessageLookupByLibrary.simpleMessage("+ from Explorer"),
    "addFromExplorerNone": MessageLookupByLibrary.simpleMessage(
      "Open a site first; its nodes can then be added here as @ chips.",
    ),
    "addGrant": MessageLookupByLibrary.simpleMessage("Add a grant"),
    "addInput": MessageLookupByLibrary.simpleMessage("Add an input"),
    "addOutput": MessageLookupByLibrary.simpleMessage("Add output"),
    "addOutputNote": MessageLookupByLibrary.simpleMessage(
      "Sends this site\'s data out: a platform, a database, a file store or a chat.",
    ),
    "addPair": MessageLookupByLibrary.simpleMessage("Add a case"),
    "addPoint": MessageLookupByLibrary.simpleMessage("Add point"),
    "addPort": MessageLookupByLibrary.simpleMessage("Add a port"),
    "addPrefix": MessageLookupByLibrary.simpleMessage("+ prefix"),
    "addPrefixButton": MessageLookupByLibrary.simpleMessage("Stage"),
    "addPrefixHint": MessageLookupByLibrary.simpleMessage("wy/…"),
    "addPrefixNote": m5,
    "addPrefixTitle": MessageLookupByLibrary.simpleMessage("Add a prefix"),
    "addStandby": MessageLookupByLibrary.simpleMessage("Add a standby gateway"),
    "addUser": MessageLookupByLibrary.simpleMessage("Add a user"),
    "addWatchPath": MessageLookupByLibrary.simpleMessage("Add a point"),
    "addWatchPathNote": MessageLookupByLibrary.simpleMessage(
      "Record one more point (a key under downstream, dataflows or storage).",
    ),
    "adminsOnly": MessageLookupByLibrary.simpleMessage(
      "Users are managed by the gateway\'s administrators.",
    ),
    "agoDays": m6,
    "agoHours": m7,
    "agoMinutes": m8,
    "agoNow": MessageLookupByLibrary.simpleMessage("just now"),
    "allRecordedPoints": MessageLookupByLibrary.simpleMessage(
      "All recorded points",
    ),
    "allowAllLinks": MessageLookupByLibrary.simpleMessage("Allow all links"),
    "allowAllLinksNote": MessageLookupByLibrary.simpleMessage(
      "Every new CN from this CA becomes a link at once, no approval. A leaked certificate gets in.",
    ),
    "andWord": MessageLookupByLibrary.simpleMessage("and"),
    "answerBroker": MessageLookupByLibrary.simpleMessage("Broker"),
    "answerButton": MessageLookupByLibrary.simpleMessage("Answer"),
    "answerFailed": m9,
    "answerFrom": MessageLookupByLibrary.simpleMessage("From"),
    "answerHint": MessageLookupByLibrary.simpleMessage(
      "Answer in your own words (Cmd+Enter)",
    ),
    "answerHttp": m10,
    "answerLink": MessageLookupByLibrary.simpleMessage("Link"),
    "answerMs": m11,
    "answerName": MessageLookupByLibrary.simpleMessage("Name"),
    "answerNoRoute": MessageLookupByLibrary.simpleMessage("no network route"),
    "answerNotGateway": MessageLookupByLibrary.simpleMessage(
      "not a WYRM gateway",
    ),
    "answerNotSaved": MessageLookupByLibrary.simpleMessage(
      "Cannot save the answer",
    ),
    "answerRefusedAfter": m12,
    "answerRights": MessageLookupByLibrary.simpleMessage("Rights"),
    "answerRuns": MessageLookupByLibrary.simpleMessage("Runs"),
    "answerSaved": m13,
    "answerSeconds": m14,
    "answerTimedOut": MessageLookupByLibrary.simpleMessage("timed out"),
    "answerUntrusted": MessageLookupByLibrary.simpleMessage(
      "certificate is not trusted",
    ),
    "answerWaitingNote": MessageLookupByLibrary.simpleMessage(
      "The assistant waits for your answer. Nothing is planned before it. A restart of the broker ends a task that waits.",
    ),
    "answerWrongShape": m15,
    "apiKeyNotSet": MessageLookupByLibrary.simpleMessage("not set"),
    "apiKeySet": MessageLookupByLibrary.simpleMessage("set · never shown"),
    "apiKeyUnknown": m16,
    "appTitle": MessageLookupByLibrary.simpleMessage("WYRM Studio"),
    "apply": MessageLookupByLibrary.simpleMessage("Apply"),
    "applyChanges": m17,
    "applyProfile": MessageLookupByLibrary.simpleMessage("Apply profile"),
    "approve": MessageLookupByLibrary.simpleMessage("Approve"),
    "approveBrokerNote": MessageLookupByLibrary.simpleMessage(
      "Approve admits it as a downstream broker with the relays above. Compare the key with its sys/upstream/<this site>/key first.",
    ),
    "approveByAgent": m18,
    "approveCount": m19,
    "approveLinkNote": MessageLookupByLibrary.simpleMessage(
      "Approve makes it an external link with its own branch and a link token; copy the token to the device. The router reloads for about a second. Reject refuses this CN from now on.",
    ),
    "approveNone": MessageLookupByLibrary.simpleMessage(
      "Tick at least one step.",
    ),
    "approveOtherSite": m20,
    "approveReasonNote": MessageLookupByLibrary.simpleMessage(
      "Approving in Studio comes with its next step. Approve with wyrm-agent for now.",
    ),
    "approveRefused": m21,
    "approveRefusedChanged": MessageLookupByLibrary.simpleMessage(
      "the plan or its ticks changed after they were shown. Read the plan again and approve what it says now.",
    ),
    "approveRefusedHint": MessageLookupByLibrary.simpleMessage(
      "Untick the step it names and approve the rest. When the plan is done, ask for the steps left out as a follow-up: they are approved then.",
    ),
    "approveRefusedUnseen": m22,
    "approveReveal": m23,
    "approveSigns": m24,
    "areaCoil": MessageLookupByLibrary.simpleMessage("Coil"),
    "areaDiscrete": MessageLookupByLibrary.simpleMessage("DI"),
    "areaHolding": MessageLookupByLibrary.simpleMessage("HR"),
    "areaInput": MessageLookupByLibrary.simpleMessage("IR"),
    "argsMasked": MessageLookupByLibrary.simpleMessage(
      "The schema of this step is not known yet (an earlier step makes its node): its arguments are masked, and none goes into a saved plan.",
    ),
    "askAdminFor": m25,
    "askAdminReason": MessageLookupByLibrary.simpleMessage(
      "The broker has no call to send a request to an admin yet.",
    ),
    "askButton": MessageLookupByLibrary.simpleMessage("Ask"),
    "askHint": MessageLookupByLibrary.simpleMessage(
      "Ask for a change, or a question about the network (Cmd+Enter)",
    ),
    "asksToJoin": MessageLookupByLibrary.simpleMessage("asks to join"),
    "asksToJoinRelays": m26,
    "asksToRelay": m27,
    "attrNo": MessageLookupByLibrary.simpleMessage("no"),
    "attrPhotoSize": m28,
    "attrPhotoUnreadable": MessageLookupByLibrary.simpleMessage(
      "The photo cannot be shown.",
    ),
    "attrPresetAd": MessageLookupByLibrary.simpleMessage("Active Directory"),
    "attrPresetEntra": MessageLookupByLibrary.simpleMessage(
      "Microsoft Entra ID",
    ),
    "attrPresetGoogle": MessageLookupByLibrary.simpleMessage("Google"),
    "attrPresetKeycloak": MessageLookupByLibrary.simpleMessage("Keycloak"),
    "attrPresetOkta": MessageLookupByLibrary.simpleMessage("Okta"),
    "attrPresetOpenLdap": MessageLookupByLibrary.simpleMessage(
      "OpenLDAP (inetOrgPerson)",
    ),
    "attrProblemBinary": MessageLookupByLibrary.simpleMessage(
      "binary: map it as a photo, or not at all",
    ),
    "attrProblemControlChars": MessageLookupByLibrary.simpleMessage(
      "has control characters",
    ),
    "attrProblemHostNotListed": MessageLookupByLibrary.simpleMessage(
      "picture host not listed",
    ),
    "attrProblemMissing": MessageLookupByLibrary.simpleMessage("not there"),
    "attrProblemNotImage": MessageLookupByLibrary.simpleMessage(
      "not a JPEG, PNG or WebP image",
    ),
    "attrProblemNotJson": MessageLookupByLibrary.simpleMessage(
      "UserInfo is not JSON (a signed answer is not read)",
    ),
    "attrProblemOverBudget": MessageLookupByLibrary.simpleMessage(
      "over 4 KiB for one person",
    ),
    "attrProblemSubMismatch": MessageLookupByLibrary.simpleMessage(
      "UserInfo names another person",
    ),
    "attrProblemTooLarge": MessageLookupByLibrary.simpleMessage(
      "photo over 64 KiB",
    ),
    "attrProblemTooLong": MessageLookupByLibrary.simpleMessage(
      "longer than 256 characters",
    ),
    "attrProblemUnreachable": MessageLookupByLibrary.simpleMessage("no answer"),
    "attrProblemWrongType": MessageLookupByLibrary.simpleMessage(
      "not of this type",
    ),
    "attrSourceIdToken": MessageLookupByLibrary.simpleMessage("ID token"),
    "attrSourceUserInfo": MessageLookupByLibrary.simpleMessage("UserInfo"),
    "attrTransformNone": MessageLookupByLibrary.simpleMessage("none"),
    "attrTransformRdn": MessageLookupByLibrary.simpleMessage(
      "first part of a DN",
    ),
    "attrTypeFlag": MessageLookupByLibrary.simpleMessage("yes or no"),
    "attrTypeImage": MessageLookupByLibrary.simpleMessage("photo"),
    "attrTypeList": MessageLookupByLibrary.simpleMessage("list"),
    "attrTypeNumber": MessageLookupByLibrary.simpleMessage("number"),
    "attrTypeText": MessageLookupByLibrary.simpleMessage("text"),
    "attrYes": MessageLookupByLibrary.simpleMessage("yes"),
    "attrsLoading": MessageLookupByLibrary.simpleMessage(
      "The values are being read from the provider.",
    ),
    "attrsMemoryOnly": MessageLookupByLibrary.simpleMessage(
      "Kept in memory only. After a restart they are read again from the provider.",
    ),
    "attrsRead": m29,
    "attrsReadFrom": m30,
    "attrsStale": MessageLookupByLibrary.simpleMessage(
      "The last read failed: these values are from the time below.",
    ),
    "attrsTitle": MessageLookupByLibrary.simpleMessage("Attributes"),
    "attrsUnavailable": MessageLookupByLibrary.simpleMessage(
      "No values now: the provider cannot be asked. They come back at the next sign-in or read.",
    ),
    "attrsYoursNote": MessageLookupByLibrary.simpleMessage(
      "What your company sign-in says about you. Pages can show it; it never gives a right.",
    ),
    "attrsYoursTitle": MessageLookupByLibrary.simpleMessage("About you"),
    "auditDone": MessageLookupByLibrary.simpleMessage("done"),
    "auditNeeds": MessageLookupByLibrary.simpleMessage(
      "The audit needs config on sys/audit.",
    ),
    "auditRefused": m31,
    "back": MessageLookupByLibrary.simpleMessage("Back"),
    "backToLinks": MessageLookupByLibrary.simpleMessage("Back to Links"),
    "backupPassphrase": MessageLookupByLibrary.simpleMessage(
      "Passphrase of the backup",
    ),
    "backupPassphraseNote": MessageLookupByLibrary.simpleMessage(
      "Only for a backup sealed with one. One sealed for its site needs none and opens only on a broker with that site\'s keys. Studio never stores it.",
    ),
    "backupReplaces": m32,
    "backupRightsAsk": MessageLookupByLibrary.simpleMessage(
      "the broker asks if needed",
    ),
    "backupRightsNote": MessageLookupByLibrary.simpleMessage(
      "Needed when the link has grants or a network allowlist: without it the broker lists them and installs nothing. Its token, certificate and requester key are new.",
    ),
    "bakAbout": m33,
    "bakAll": MessageLookupByLibrary.simpleMessage("All"),
    "bakBackUp": MessageLookupByLibrary.simpleMessage("Back up…"),
    "bakCancelDownload": MessageLookupByLibrary.simpleMessage(
      "Cancel the download",
    ),
    "bakCard": MessageLookupByLibrary.simpleMessage("Backups"),
    "bakCardEmpty": MessageLookupByLibrary.simpleMessage(
      "No backup is kept on the broker.",
    ),
    "bakCardNote": m34,
    "bakCardOld": MessageLookupByLibrary.simpleMessage(
      "This broker has no backups from Studio (it runs a wyrmd before ADR 0048). Use the commands below.",
    ),
    "bakChooseConnection": MessageLookupByLibrary.simpleMessage(
      "Choose a link and a connection",
    ),
    "bakChooseFolder": m35,
    "bakConsistent": MessageLookupByLibrary.simpleMessage(
      "Each store is read at one consistent moment, inside its own read transaction; the broker keeps running and writing.",
    ),
    "bakDo": MessageLookupByLibrary.simpleMessage("Back up"),
    "bakDoLink": m36,
    "bakDoneSub": m37,
    "bakDoneTitle": MessageLookupByLibrary.simpleMessage("Backup ready"),
    "bakDownload": MessageLookupByLibrary.simpleMessage("Download…"),
    "bakDownloading": m38,
    "bakFactBy": MessageLookupByLibrary.simpleMessage("Made by"),
    "bakFactContents": MessageLookupByLibrary.simpleMessage("Contents"),
    "bakFactLink": MessageLookupByLibrary.simpleMessage("Link"),
    "bakFactSealed": MessageLookupByLibrary.simpleMessage("Secrets"),
    "bakFactSent": MessageLookupByLibrary.simpleMessage("Sent to"),
    "bakFailed": MessageLookupByLibrary.simpleMessage(
      "The broker did not make the backup",
    ),
    "bakFailedTitle": m39,
    "bakKeysNeedPassphrase": MessageLookupByLibrary.simpleMessage(
      "Give a passphrase of at least 12 characters below: the keys are sealed with it.",
    ),
    "bakKeysNeverSent": MessageLookupByLibrary.simpleMessage(
      "A backup with Keys and secrets is never sent: download it at the site\'s own gateway.",
    ),
    "bakKeysWarning": m40,
    "bakKindFull": MessageLookupByLibrary.simpleMessage("broker"),
    "bakKindLink": m41,
    "bakKindPreRestore": MessageLookupByLibrary.simpleMessage(
      "before a restore",
    ),
    "bakKindPreUpdate": MessageLookupByLibrary.simpleMessage(
      "before an update",
    ),
    "bakLast30": MessageLookupByLibrary.simpleMessage("Last 30 days"),
    "bakLast7": MessageLookupByLibrary.simpleMessage("Last 7 days"),
    "bakLast90": MessageLookupByLibrary.simpleMessage("Last 90 days"),
    "bakLinkRestoreNote": MessageLookupByLibrary.simpleMessage(
      "Restore it with Links › Add a link › From backup: on this broker (it replaces the link, after a restore point) or on another one as a new link.",
    ),
    "bakNeedsConfig": MessageLookupByLibrary.simpleMessage("config on sys"),
    "bakNeedsConfigLinks": MessageLookupByLibrary.simpleMessage(
      "config on sys/links",
    ),
    "bakNoBackups": MessageLookupByLibrary.simpleMessage(
      "This broker makes no backups for Studio (a wyrmd before ADR 0048).",
    ),
    "bakNoConnections": MessageLookupByLibrary.simpleMessage(
      "This link has no connection.",
    ),
    "bakNoSendLinks": MessageLookupByLibrary.simpleMessage(
      "The host lists no file-store link for backups (backups.send_links in wyrmd.json5).",
    ),
    "bakNotRead": MessageLookupByLibrary.simpleMessage(
      "The broker described its backups in a form this Studio does not read, so none is offered here. The field is in the log; see Problems.",
    ),
    "bakNotReadYet": MessageLookupByLibrary.simpleMessage(
      "The backups of this broker are not read yet.",
    ),
    "bakOffline": MessageLookupByLibrary.simpleMessage(
      "When the broker does not start",
    ),
    "bakOfflineNote": MessageLookupByLibrary.simpleMessage(
      "The offline way, for a broker that does not start or a host without Studio: a copy of data_dir made on the host. The steps, ready to copy:",
    ),
    "bakOpen": MessageLookupByLibrary.simpleMessage("Open"),
    "bakPassphrase": MessageLookupByLibrary.simpleMessage(
      "Passphrase for the keys and secrets",
    ),
    "bakPassphraseLink": MessageLookupByLibrary.simpleMessage(
      "Passphrase for its private data",
    ),
    "bakPassphraseLinkNote": MessageLookupByLibrary.simpleMessage(
      "With it the file opens on any broker. Without it Private data is sealed for this site and opens only on a broker with its keys. Studio never stores it.",
    ),
    "bakPassphraseNote": MessageLookupByLibrary.simpleMessage(
      "Seals Keys and secrets and the links\' secrets (Argon2id). Without it the keys stay out and link secrets are sealed for this site. Studio never stores it.",
    ),
    "bakPassphraseShort": m42,
    "bakProgressSub": MessageLookupByLibrary.simpleMessage(
      "You can close this; the broker finishes it and keeps it under Backups.",
    ),
    "bakProgressTitle": m43,
    "bakReadAgain": MessageLookupByLibrary.simpleMessage("Read again"),
    "bakReadFailed": MessageLookupByLibrary.simpleMessage(
      "The backups of this broker could not be read, so none is offered here. The error is in Problems.",
    ),
    "bakRemoveNote": MessageLookupByLibrary.simpleMessage(
      "The file is deleted from the broker. A copy you downloaded or sent stays.",
    ),
    "bakRemoveRow": MessageLookupByLibrary.simpleMessage(
      "Remove it from the broker",
    ),
    "bakRemoveTitle": m44,
    "bakRestore": MessageLookupByLibrary.simpleMessage("Restore…"),
    "bakRowFailed": MessageLookupByLibrary.simpleMessage("failed"),
    "bakRowNotRead": MessageLookupByLibrary.simpleMessage(
      "not read: in a form this Studio does not know",
    ),
    "bakRowRunning": m45,
    "bakRowSending": m46,
    "bakSaved": m47,
    "bakSavedNote": m48,
    "bakSavedTo": m49,
    "bakSealedBroker": m50,
    "bakSealedNone": MessageLookupByLibrary.simpleMessage("none in it"),
    "bakSealedPassphrase": MessageLookupByLibrary.simpleMessage(
      "sealed with the passphrase",
    ),
    "bakSecConfig": MessageLookupByLibrary.simpleMessage(
      "wyrmd.json5 (read only)",
    ),
    "bakSecConfigNote": MessageLookupByLibrary.simpleMessage(
      "The configuration with secrets masked, for reference; a restore never writes it.",
    ),
    "bakSecControl": MessageLookupByLibrary.simpleMessage("Control plane"),
    "bakSecControlNote": MessageLookupByLibrary.simpleMessage(
      "Registry (links, grants, peers, tokens), users and roles, flow store, audit. Needed to restore anything else.",
    ),
    "bakSecData": MessageLookupByLibrary.simpleMessage("Private data"),
    "bakSecDataNote": MessageLookupByLibrary.simpleMessage(
      "Its secrets and its private directory: the runtime edits of a driver (connections, devices, points), a portable app\'s store.",
    ),
    "bakSecDataflows": MessageLookupByLibrary.simpleMessage("Dataflows"),
    "bakSecDataflowsNote": MessageLookupByLibrary.simpleMessage(
      "The artifacts of the flow engine; the flows themselves are in the control plane.",
    ),
    "bakSecHistory": MessageLookupByLibrary.simpleMessage("History"),
    "bakSecHistoryNote": MessageLookupByLibrary.simpleMessage(
      "The recorded days of the historian and its index.",
    ),
    "bakSecKeys": MessageLookupByLibrary.simpleMessage("Keys and secrets"),
    "bakSecKeysNote": MessageLookupByLibrary.simpleMessage(
      "Site CA, state and secrets keys, gateway keys, link tokens and sealed secrets. Sealed with the passphrase below.",
    ),
    "bakSecLinkHistoryNote": MessageLookupByLibrary.simpleMessage(
      "The recorded rows of its points.",
    ),
    "bakSecLinks": MessageLookupByLibrary.simpleMessage("Links"),
    "bakSecLinksNote": MessageLookupByLibrary.simpleMessage(
      "Per link: its definition, its secrets and its private data, sealed. Their packages go in too.",
    ),
    "bakSecPackage": MessageLookupByLibrary.simpleMessage("Package"),
    "bakSecPackageNote": MessageLookupByLibrary.simpleMessage(
      "The package it runs, as its files, so it restores where the repository cannot be reached.",
    ),
    "bakSecPackages": MessageLookupByLibrary.simpleMessage(
      "Installed packages",
    ),
    "bakSecPackagesNote": MessageLookupByLibrary.simpleMessage(
      "Every installed package as its files, so a restore needs no repository.",
    ),
    "bakSecSettings": MessageLookupByLibrary.simpleMessage("Settings"),
    "bakSecSettingsNote": MessageLookupByLibrary.simpleMessage(
      "The link\'s definition: driver, mode, params, grants.",
    ),
    "bakSecStorage": MessageLookupByLibrary.simpleMessage("Broker storage"),
    "bakSecStorageNote": MessageLookupByLibrary.simpleMessage(
      "The storage tree and its values, with a JSON export for people.",
    ),
    "bakSecretsHost": MessageLookupByLibrary.simpleMessage(
      "The host does not let secrets leave this broker (backups.export_secrets is false in wyrmd.json5). Secrets are sealed for this site.",
    ),
    "bakSecretsUpstream": MessageLookupByLibrary.simpleMessage(
      "This session reaches the site through an upstream broker: its keys and a passphrase-sealed file never travel up. Sign in at the site\'s own gateway.",
    ),
    "bakSend": MessageLookupByLibrary.simpleMessage("Send"),
    "bakSendConnection": MessageLookupByLibrary.simpleMessage("Connection"),
    "bakSendFailed": m51,
    "bakSendFolder": MessageLookupByLibrary.simpleMessage(
      "Folder (set on the host)",
    ),
    "bakSendLink": MessageLookupByLibrary.simpleMessage("File-store link"),
    "bakSendPath": MessageLookupByLibrary.simpleMessage(
      "File name or sub-path",
    ),
    "bakSendPathNote": MessageLookupByLibrary.simpleMessage(
      "Empty: the backup\'s own file name. A sub-folder must exist; a name that exists is refused, never replaced.",
    ),
    "bakSending": m52,
    "bakSensitive": MessageLookupByLibrary.simpleMessage(
      "A backup is as sensitive as the broker\'s data directory: keep it where only administrators reach it.",
    ),
    "bakShow": MessageLookupByLibrary.simpleMessage("Show in Backups"),
    "bakStepWriting": MessageLookupByLibrary.simpleMessage("Writing the file"),
    "bakSub": MessageLookupByLibrary.simpleMessage(
      "Pick what goes in. One .wyrm-backup file (a zip with a manifest); the broker keeps running while it is made.",
    ),
    "bakSubLink": m53,
    "bakTagAlways": MessageLookupByLibrary.simpleMessage("always"),
    "bakTagPassphrase": MessageLookupByLibrary.simpleMessage("passphrase"),
    "bakTagSite": MessageLookupByLibrary.simpleMessage("sealed for this site"),
    "bakTitle": m54,
    "bakTitleLink": m55,
    "bakWhatGoesIn": MessageLookupByLibrary.simpleMessage("What goes in"),
    "bakWhere": MessageLookupByLibrary.simpleMessage("Where"),
    "bakWhereBroker": MessageLookupByLibrary.simpleMessage(
      "Keep on the broker",
    ),
    "bakWhereBrokerNote": m56,
    "bakWhereComputer": MessageLookupByLibrary.simpleMessage("This computer"),
    "bakWhereComputerNote": m57,
    "bakWhereStore": MessageLookupByLibrary.simpleMessage("File store link…"),
    "bakWhereStoreNote": MessageLookupByLibrary.simpleMessage(
      "A file-store link (S3, WebDAV, a disk) takes it from the broker without passing through this computer.",
    ),
    "bakWorking": MessageLookupByLibrary.simpleMessage("Backing up…"),
    "bindDo": MessageLookupByLibrary.simpleMessage("Bind"),
    "bindFailed": MessageLookupByLibrary.simpleMessage("It did not answer."),
    "bindHint": MessageLookupByLibrary.simpleMessage(
      "Drag an output here to bind",
    ),
    "bindKey": MessageLookupByLibrary.simpleMessage("Key"),
    "bindNote": MessageLookupByLibrary.simpleMessage(
      "Pick a value. You see what you may read.",
    ),
    "bindNothing": MessageLookupByLibrary.simpleMessage("Nothing below it."),
    "bindReading": MessageLookupByLibrary.simpleMessage("Reading…"),
    "bindRelative": MessageLookupByLibrary.simpleMessage(
      "Write it relative to the page\'s variable",
    ),
    "bindRemove": MessageLookupByLibrary.simpleMessage("Remove the binding"),
    "bindTitle": m58,
    "bindWritable": MessageLookupByLibrary.simpleMessage("writable"),
    "block": MessageLookupByLibrary.simpleMessage("Block"),
    "blockForm": MessageLookupByLibrary.simpleMessage("Form"),
    "blockInputs": MessageLookupByLibrary.simpleMessage("Inputs"),
    "blockOutputs": MessageLookupByLibrary.simpleMessage("Outputs"),
    "blocksCount": m59,
    "boundMark": MessageLookupByLibrary.simpleMessage("bound"),
    "branchOrTag": MessageLookupByLibrary.simpleMessage("branch or tag"),
    "bringOne": MessageLookupByLibrary.simpleMessage(
      "Choose a file or type where the package is.",
    ),
    "brokerLog": MessageLookupByLibrary.simpleMessage("Log"),
    "brokerRefused": MessageLookupByLibrary.simpleMessage(
      "The broker refused a change; the ones after it were not applied.",
    ),
    "brokerSays": MessageLookupByLibrary.simpleMessage("The broker says"),
    "brokerWaiting": MessageLookupByLibrary.simpleMessage("Broker waiting"),
    "brokersDevices": m60,
    "builtIn": MessageLookupByLibrary.simpleMessage("built in"),
    "builtInDriver": m61,
    "builtInSummary": MessageLookupByLibrary.simpleMessage(
      "Built into wyrmd · nothing to download",
    ),
    "bupBackOn": m62,
    "bupBackOnNote": m63,
    "bupCard": MessageLookupByLibrary.simpleMessage("Broker version"),
    "bupCardAvailable": m64,
    "bupCardCurrent": m65,
    "bupCardRolledBack": m66,
    "bupCardTrial": m67,
    "bupCheckConfig": MessageLookupByLibrary.simpleMessage(
      "The new binary accepts this configuration",
    ),
    "bupCheckConfigNote": MessageLookupByLibrary.simpleMessage(
      "The new wyrmd runs its check on the configuration of this broker.",
    ),
    "bupCheckRoom": MessageLookupByLibrary.simpleMessage("Room for it"),
    "bupCheckRoomNote": MessageLookupByLibrary.simpleMessage(
      "The binary and the pre-update backup fit the disk.",
    ),
    "bupCheckSchema": MessageLookupByLibrary.simpleMessage(
      "A store format may move",
    ),
    "bupCheckSchemaNote": m68,
    "bupCheckSigned": MessageLookupByLibrary.simpleMessage(
      "The release is signed",
    ),
    "bupCheckSignedNote": MessageLookupByLibrary.simpleMessage(
      "The Ed25519 signature of the release key and the SHA-256 of the archive.",
    ),
    "bupCheckStandby": MessageLookupByLibrary.simpleMessage(
      "A standby is updated first",
    ),
    "bupCheckStandbyNote": MessageLookupByLibrary.simpleMessage(
      "When a standby follows this broker and the release changes the replication protocol, the broker refuses until the standby runs the new version.",
    ),
    "bupChecked": MessageLookupByLibrary.simpleMessage(
      "Checked before anything changes",
    ),
    "bupClosing": MessageLookupByLibrary.simpleMessage(
      "Closing Studio does not stop it.",
    ),
    "bupDo": MessageLookupByLibrary.simpleMessage("Back up and update"),
    "bupDoneBack": MessageLookupByLibrary.simpleMessage(
      "Router, gateway, links back",
    ),
    "bupDoneConfirmed": MessageLookupByLibrary.simpleMessage("Confirmed"),
    "bupDonePreBackup": MessageLookupByLibrary.simpleMessage(
      "Pre-update backup",
    ),
    "bupDoneRestart": m69,
    "bupDoneStaged": m70,
    "bupExternal": MessageLookupByLibrary.simpleMessage(
      "This broker does not replace itself (updates.mode: \"external\": a container or a distribution package). The image is changed where the container is defined, and the data volume carries the state across.",
    ),
    "bupExternalBackup": MessageLookupByLibrary.simpleMessage(
      "Studio still makes the backup for you before you do it.",
    ),
    "bupFactAudit": MessageLookupByLibrary.simpleMessage("Audit"),
    "bupFactDown": MessageLookupByLibrary.simpleMessage("Without the broker"),
    "bupFactLinks": MessageLookupByLibrary.simpleMessage("Links back"),
    "bupFactNow": MessageLookupByLibrary.simpleMessage("Now"),
    "bupFactReason": MessageLookupByLibrary.simpleMessage("Reason"),
    "bupFactRollBack": MessageLookupByLibrary.simpleMessage("Roll back"),
    "bupFactTried": MessageLookupByLibrary.simpleMessage("Tried"),
    "bupFactVersion": MessageLookupByLibrary.simpleMessage("Version"),
    "bupHide": MessageLookupByLibrary.simpleMessage("Hide"),
    "bupHow": MessageLookupByLibrary.simpleMessage("How it goes"),
    "bupLinksBack": m71,
    "bupLost": m72,
    "bupMakeBackup": MessageLookupByLibrary.simpleMessage("Make the backup"),
    "bupMeanwhile": MessageLookupByLibrary.simpleMessage(
      "Links on other machines walk to their next endpoint or wait; devices keep their last outputs. Values recorded by links during the restart are not lost if the link buffers them.",
    ),
    "bupNeedsConfig": MessageLookupByLibrary.simpleMessage(
      "Needs config on sys · audited",
    ),
    "bupOnTrial": MessageLookupByLibrary.simpleMessage(
      "The gateway is back; the new version is on trial.",
    ),
    "bupOpenLog": m73,
    "bupPillContainer": MessageLookupByLibrary.simpleMessage("container"),
    "bupPillRestarting": MessageLookupByLibrary.simpleMessage("restarting"),
    "bupReconnecting": MessageLookupByLibrary.simpleMessage("Reconnecting…"),
    "bupRestarting": m74,
    "bupRollBackNote": MessageLookupByLibrary.simpleMessage(
      "The broker restarts on the version before and restores the pre-update backup of its control plane. Changes made after the update are lost.",
    ),
    "bupRollBackTitle": m75,
    "bupRollBackUntil": m76,
    "bupRolledBack": MessageLookupByLibrary.simpleMessage("Update rolled back"),
    "bupRuns": m77,
    "bupRunsNote": m78,
    "bupSeconds": m79,
    "bupShow": MessageLookupByLibrary.simpleMessage("Show…"),
    "bupStep1": MessageLookupByLibrary.simpleMessage(
      "Pre-update backup of the control plane, secrets sealed (kept until the update is confirmed).",
    ),
    "bupStep2": m80,
    "bupStep3": m81,
    "bupStep4": m82,
    "bupStep5": m83,
    "bupSub": MessageLookupByLibrary.simpleMessage(
      "From the release channel of this broker · the broker restarts once",
    ),
    "bupTitle": m84,
    "bupType": m85,
    "bupUpdate": MessageLookupByLibrary.simpleMessage("Update…"),
    "bupUpdated": m86,
    "bupUpdating": m87,
    "bupUpdatingSub": MessageLookupByLibrary.simpleMessage(
      "This screen reconnects by itself.",
    ),
    "caSigned": m88,
    "canDoNothing": MessageLookupByLibrary.simpleMessage(
      "nothing: no read, no write",
    ),
    "cancel": MessageLookupByLibrary.simpleMessage("Cancel"),
    "cancelTask": MessageLookupByLibrary.simpleMessage("Cancel task"),
    "cannotReachGateway": MessageLookupByLibrary.simpleMessage(
      "Cannot reach the gateway",
    ),
    "cantReachGateway": MessageLookupByLibrary.simpleMessage(
      "Can’t reach this gateway",
    ),
    "catalogAll": MessageLookupByLibrary.simpleMessage("All"),
    "catalogNote": MessageLookupByLibrary.simpleMessage(
      "Built in: in wyrmd, nothing to download. Package: from the index in packages.repository, SHA-256 checked; a broker lists only packages it can install.",
    ),
    "catalogProcessForm": m89,
    "cbBadName": MessageLookupByLibrary.simpleMessage(
      "A name has letters, digits and _ only",
    ),
    "cbBadPort": MessageLookupByLibrary.simpleMessage(
      "A port\'s name has letters, digits and _ only",
    ),
    "cbCreate": MessageLookupByLibrary.simpleMessage("Create"),
    "cbDefault": MessageLookupByLibrary.simpleMessage("default"),
    "cbDescription": MessageLookupByLibrary.simpleMessage("Description"),
    "cbDuplicate": MessageLookupByLibrary.simpleMessage(
      "Two ports have the same name",
    ),
    "cbInputs": MessageLookupByLibrary.simpleMessage("Inputs"),
    "cbLimit": MessageLookupByLibrary.simpleMessage(
      "At most 64 blocks, and 64 inputs and 64 outputs each",
    ),
    "cbName": MessageLookupByLibrary.simpleMessage("Name"),
    "cbNone": MessageLookupByLibrary.simpleMessage("none"),
    "cbNote": m90,
    "cbOutputs": MessageLookupByLibrary.simpleMessage("Outputs"),
    "cbTaken": MessageLookupByLibrary.simpleMessage(
      "This flow already has a block of this name",
    ),
    "cbTitle": MessageLookupByLibrary.simpleMessage("Create custom block"),
    "cfgApiKey": MessageLookupByLibrary.simpleMessage("API key secret"),
    "cfgApproval": MessageLookupByLibrary.simpleMessage("Approval for"),
    "cfgBudget": MessageLookupByLibrary.simpleMessage("Tokens a day"),
    "cfgModel": MessageLookupByLibrary.simpleMessage("Model"),
    "cfgPrefixes": MessageLookupByLibrary.simpleMessage("May change"),
    "changeAnswers": MessageLookupByLibrary.simpleMessage("Change the answers"),
    "changeFieldOf": m91,
    "changeKeys": m92,
    "changeOff": MessageLookupByLibrary.simpleMessage("off"),
    "changeOn": MessageLookupByLibrary.simpleMessage("on"),
    "changeOpAdd": MessageLookupByLibrary.simpleMessage("Add"),
    "changeOpEdit": MessageLookupByLibrary.simpleMessage("Edit"),
    "changeOpRemove": MessageLookupByLibrary.simpleMessage("Remove"),
    "changeRev": m93,
    "changeRevOf": m94,
    "changesGuess": m95,
    "checkAtRun": MessageLookupByLibrary.simpleMessage(
      "checked when it runs: an earlier step makes this node",
    ),
    "checkFailed": MessageLookupByLibrary.simpleMessage(
      "The package did not pass: bring another one.",
    ),
    "checkNow": MessageLookupByLibrary.simpleMessage(
      "checked against the live tree",
    ),
    "checkYourConnection": MessageLookupByLibrary.simpleMessage(
      "Check your connection and try again.",
    ),
    "checkedHere": MessageLookupByLibrary.simpleMessage(
      "Checked here; the broker checks again before it installs.",
    ),
    "checkingGateway": MessageLookupByLibrary.simpleMessage(
      "Checking the gateway",
    ),
    "childCount": m96,
    "childrenNote": MessageLookupByLibrary.simpleMessage(
      "Select a row: a node opens in the tree, a value opens in the inspector.",
    ),
    "chkAfterDownload": MessageLookupByLibrary.simpleMessage(
      "checked by the broker after the download",
    ),
    "chkArchive": MessageLookupByLibrary.simpleMessage("Archive"),
    "chkAsNewLink": MessageLookupByLibrary.simpleMessage(
      "checked by the broker as a new link",
    ),
    "chkBackupParts": MessageLookupByLibrary.simpleMessage(
      "Archive, manifest, link",
    ),
    "chkBinaries": MessageLookupByLibrary.simpleMessage("Binaries"),
    "chkComponent": MessageLookupByLibrary.simpleMessage("Component"),
    "chkComponentMissing": m97,
    "chkDownload": MessageLookupByLibrary.simpleMessage("Download"),
    "chkEntries": m98,
    "chkEntryMissing": m99,
    "chkFetched": m100,
    "chkFetchedIt": MessageLookupByLibrary.simpleMessage(
      "it is fetched by the broker",
    ),
    "chkKib": m101,
    "chkKibAndFiles": m102,
    "chkKind": MessageLookupByLibrary.simpleMessage("Kind"),
    "chkLink": MessageLookupByLibrary.simpleMessage("Link"),
    "chkLinkFrom": m103,
    "chkLinkParts": MessageLookupByLibrary.simpleMessage(
      "Definition, grants, package files",
    ),
    "chkManifest": MessageLookupByLibrary.simpleMessage("Manifest"),
    "chkMissing": m104,
    "chkMissingFields": m105,
    "chkNameVersion": MessageLookupByLibrary.simpleMessage("Name and version"),
    "chkNameVersionBad": m106,
    "chkNeedsEntries": MessageLookupByLibrary.simpleMessage(
      "a process package needs entries per host",
    ),
    "chkNoEntryFor": m107,
    "chkNoManifest": m108,
    "chkNoSecrets": MessageLookupByLibrary.simpleMessage("none in the file"),
    "chkNone": MessageLookupByLibrary.simpleMessage("(none)"),
    "chkNotJson": m109,
    "chkNotJsonAt": m110,
    "chkNotObject": m111,
    "chkNotReadHere": m112,
    "chkNotWasm": MessageLookupByLibrary.simpleMessage("not WebAssembly"),
    "chkNotWasmFile": m113,
    "chkNotZip": MessageLookupByLibrary.simpleMessage("not a zip"),
    "chkOtherKind": m114,
    "chkPackage": MessageLookupByLibrary.simpleMessage("Package"),
    "chkPackageInFile": m115,
    "chkPackageNotInFile": m116,
    "chkPathNotRelative": m117,
    "chkPaths": MessageLookupByLibrary.simpleMessage("Paths"),
    "chkPathsOk": MessageLookupByLibrary.simpleMessage("relative, no links"),
    "chkProtocol": MessageLookupByLibrary.simpleMessage("Protocol"),
    "chkProtocolOk": m118,
    "chkProtocolOther": m119,
    "chkRemoteParts": MessageLookupByLibrary.simpleMessage(
      "Archive, manifest, binaries",
    ),
    "chkRightsAsked": MessageLookupByLibrary.simpleMessage("Rights asked"),
    "chkSealedForSite": m120,
    "chkSealedPassphrase": MessageLookupByLibrary.simpleMessage(
      "sealed with a passphrase",
    ),
    "chkSecrets": MessageLookupByLibrary.simpleMessage("Secrets"),
    "chkSections": MessageLookupByLibrary.simpleMessage("Sections"),
    "chkSize": MessageLookupByLibrary.simpleMessage("Size"),
    "chkSizeAndFiles": MessageLookupByLibrary.simpleMessage("Size and files"),
    "chkSymbolicLink": m121,
    "chkThisHost": MessageLookupByLibrary.simpleMessage("This host"),
    "chkTooDeep": m122,
    "chkTooDeepProfile": m123,
    "chkTooLarge": m124,
    "chkTooLargeZipped": m125,
    "chkTooManyFiles": m126,
    "chkUnknownField": m127,
    "chkUnknownFields": m128,
    "chkUnknownName": m129,
    "chkWasm": MessageLookupByLibrary.simpleMessage("WebAssembly"),
    "chkWorld": MessageLookupByLibrary.simpleMessage("World"),
    "chkWorldByBroker": MessageLookupByLibrary.simpleMessage(
      "read from the component by the broker",
    ),
    "chkWrongForm": m130,
    "chkWrongFormProfile": m131,
    "choicesConfirm": MessageLookupByLibrary.simpleMessage("Write the plan"),
    "choicesFromCard": m132,
    "choicesNoAnswer": MessageLookupByLibrary.simpleMessage("no answer"),
    "choicesNote": MessageLookupByLibrary.simpleMessage(
      "Or answer in your own words below.",
    ),
    "choicesOwnWords": m133,
    "choicesPickOne": MessageLookupByLibrary.simpleMessage(
      "Pick an option, or answer in your own words below.",
    ),
    "choicesTitle": MessageLookupByLibrary.simpleMessage("The assistant asks"),
    "chooseBackupFile": MessageLookupByLibrary.simpleMessage(
      "Choose a .wyrm-link file",
    ),
    "chooseWasm": MessageLookupByLibrary.simpleMessage(
      "Choose a .wasm component",
    ),
    "chooseZip": MessageLookupByLibrary.simpleMessage("Choose a package .zip"),
    "clearConns": MessageLookupByLibrary.simpleMessage(
      "Clear disconnected links",
    ),
    "clearConnsNote": MessageLookupByLibrary.simpleMessage(
      "Removes external links that are not connected; their ids are retired.",
    ),
    "clearSelection": MessageLookupByLibrary.simpleMessage("Clear"),
    "closeDrawer": MessageLookupByLibrary.simpleMessage("Close (Cmd+J)"),
    "closeLabel": MessageLookupByLibrary.simpleMessage("Close"),
    "colAccountSource": MessageLookupByLibrary.simpleMessage("Source"),
    "colCertificate": MessageLookupByLibrary.simpleMessage("Certificate"),
    "colDeployedBy": MessageLookupByLibrary.simpleMessage("Deployed by"),
    "colDevices": MessageLookupByLibrary.simpleMessage("Devices"),
    "colFlow": MessageLookupByLibrary.simpleMessage("Flow"),
    "colKey": MessageLookupByLibrary.simpleMessage("Key"),
    "colKind": MessageLookupByLibrary.simpleMessage("Kind"),
    "colLevel": MessageLookupByLibrary.simpleMessage("Level"),
    "colLink": MessageLookupByLibrary.simpleMessage("Link"),
    "colLinkDevice": MessageLookupByLibrary.simpleMessage("Link · device"),
    "colMode": MessageLookupByLibrary.simpleMessage("Mode"),
    "colName": MessageLookupByLibrary.simpleMessage("Name"),
    "colOp": MessageLookupByLibrary.simpleMessage("What"),
    "colPoint": MessageLookupByLibrary.simpleMessage("Point"),
    "colPoll": MessageLookupByLibrary.simpleMessage("Poll"),
    "colProgress": MessageLookupByLibrary.simpleMessage("Progress"),
    "colQuality": MessageLookupByLibrary.simpleMessage("Quality"),
    "colReadRows": MessageLookupByLibrary.simpleMessage("Values on the trend"),
    "colReadsWrites": MessageLookupByLibrary.simpleMessage("Reads → writes"),
    "colRegister": MessageLookupByLibrary.simpleMessage("Register"),
    "colResult": MessageLookupByLibrary.simpleMessage("Result"),
    "colRole": MessageLookupByLibrary.simpleMessage("Role"),
    "colRoles": MessageLookupByLibrary.simpleMessage("Roles"),
    "colRows": MessageLookupByLibrary.simpleMessage("Rows shown"),
    "colRunsAs": MessageLookupByLibrary.simpleMessage("Runs as"),
    "colSource": MessageLookupByLibrary.simpleMessage("From"),
    "colState": MessageLookupByLibrary.simpleMessage("State"),
    "colTime": MessageLookupByLibrary.simpleMessage("Time"),
    "colType": MessageLookupByLibrary.simpleMessage("Type"),
    "colUnit": MessageLookupByLibrary.simpleMessage("Unit"),
    "colUser": MessageLookupByLibrary.simpleMessage("User"),
    "colValue": MessageLookupByLibrary.simpleMessage("Value"),
    "colVersionSource": MessageLookupByLibrary.simpleMessage(
      "Version · source",
    ),
    "colWatch": MessageLookupByLibrary.simpleMessage("Watch"),
    "colWho": MessageLookupByLibrary.simpleMessage("Who"),
    "colWhyHere": MessageLookupByLibrary.simpleMessage("Why here"),
    "colWrite": MessageLookupByLibrary.simpleMessage("Write"),
    "collecting": MessageLookupByLibrary.simpleMessage("Collecting values…"),
    "columnsAdd": MessageLookupByLibrary.simpleMessage("Add column"),
    "columnsDown": MessageLookupByLibrary.simpleMessage("Move down"),
    "columnsEmpty": MessageLookupByLibrary.simpleMessage("No columns picked"),
    "columnsName": MessageLookupByLibrary.simpleMessage("Column name"),
    "columnsUp": MessageLookupByLibrary.simpleMessage("Move up"),
    "commandNote": MessageLookupByLibrary.simpleMessage(
      "A sample on its wire presses it. Wire an event into it (a timer, a change, a point); Studio cannot press it in a running flow.",
    ),
    "composerReplaces": MessageLookupByLibrary.simpleMessage(
      "Sending asks for a new plan: this plan is replaced and can no longer be approved.",
    ),
    "condAdd": MessageLookupByLibrary.simpleMessage("Add condition"),
    "condAddGroup": MessageLookupByLibrary.simpleMessage("Add group"),
    "condAdvanced": MessageLookupByLibrary.simpleMessage("Advanced"),
    "condBack": MessageLookupByLibrary.simpleMessage("Back to conditions"),
    "condColumn": MessageLookupByLibrary.simpleMessage("Column"),
    "condCount": m134,
    "condEmpty": MessageLookupByLibrary.simpleMessage(
      "No conditions: every row passes",
    ),
    "condExprLostBody": MessageLookupByLibrary.simpleMessage(
      "The expression is removed. The conditions pick the rows again.",
    ),
    "condExprLostOk": MessageLookupByLibrary.simpleMessage(
      "Remove the expression",
    ),
    "condExprLostTitle": MessageLookupByLibrary.simpleMessage(
      "Go back to conditions?",
    ),
    "condExprNote": MessageLookupByLibrary.simpleMessage(
      "The expression picks the rows. The conditions are not used.",
    ),
    "condGroup": MessageLookupByLibrary.simpleMessage("Group"),
    "condHigh": MessageLookupByLibrary.simpleMessage("To"),
    "condInMax": m135,
    "condItemAdd": MessageLookupByLibrary.simpleMessage("New item, Enter"),
    "condItemRemove": MessageLookupByLibrary.simpleMessage("Remove the item"),
    "condLow": MessageLookupByLibrary.simpleMessage("From"),
    "condMatchAll": MessageLookupByLibrary.simpleMessage("Match all"),
    "condMatchAny": MessageLookupByLibrary.simpleMessage("Match any"),
    "condMax": m136,
    "condMode": MessageLookupByLibrary.simpleMessage("Rows that pass"),
    "condModeKeep": MessageLookupByLibrary.simpleMessage("Keep them"),
    "condModeRemove": MessageLookupByLibrary.simpleMessage("Remove them"),
    "condOpAfter": MessageLookupByLibrary.simpleMessage("after"),
    "condOpBefore": MessageLookupByLibrary.simpleMessage("before"),
    "condOpBetween": MessageLookupByLibrary.simpleMessage("between"),
    "condOpContains": MessageLookupByLibrary.simpleMessage("contains"),
    "condOpEndsWith": MessageLookupByLibrary.simpleMessage("ends with"),
    "condOpEquals": MessageLookupByLibrary.simpleMessage("equals"),
    "condOpHasValue": MessageLookupByLibrary.simpleMessage("has a value"),
    "condOpIsEmpty": MessageLookupByLibrary.simpleMessage("is empty"),
    "condOpIsFalse": MessageLookupByLibrary.simpleMessage("is false"),
    "condOpIsTrue": MessageLookupByLibrary.simpleMessage("is true"),
    "condOpMatches": MessageLookupByLibrary.simpleMessage("matches pattern"),
    "condOpOneOf": MessageLookupByLibrary.simpleMessage("is one of"),
    "condOpStartsWith": MessageLookupByLibrary.simpleMessage("starts with"),
    "condOpUnsuited": m137,
    "condOperator": MessageLookupByLibrary.simpleMessage("Operator"),
    "condPairBad": MessageLookupByLibrary.simpleMessage(
      "Between takes two numbers. The broker refuses this value.",
    ),
    "condPort": m138,
    "condRemove": MessageLookupByLibrary.simpleMessage("Remove the condition"),
    "condRemoveGroup": MessageLookupByLibrary.simpleMessage("Remove the group"),
    "condValue": MessageLookupByLibrary.simpleMessage("Value"),
    "configAllowed": MessageLookupByLibrary.simpleMessage(
      "config allowed for this upstream",
    ),
    "configureStaged": MessageLookupByLibrary.simpleMessage(
      "Configure · staged",
    ),
    "configureStagedNote": MessageLookupByLibrary.simpleMessage(
      "Staged with your other edits; applied in Review.",
    ),
    "connect": MessageLookupByLibrary.simpleMessage("Connect"),
    "connectNote": m139,
    "connectUpstream": MessageLookupByLibrary.simpleMessage(
      "Connect to an upstream",
    ),
    "connected": MessageLookupByLibrary.simpleMessage("connected"),
    "continueLabel": MessageLookupByLibrary.simpleMessage("Continue"),
    "controlPlane": MessageLookupByLibrary.simpleMessage("Control plane"),
    "copiedValue": MessageLookupByLibrary.simpleMessage("Copied"),
    "copyKey": MessageLookupByLibrary.simpleMessage("Copy key"),
    "copyKeys": MessageLookupByLibrary.simpleMessage("Copy keys"),
    "copyText": MessageLookupByLibrary.simpleMessage("Copy"),
    "copyValue": MessageLookupByLibrary.simpleMessage("Copy"),
    "couldNotConnectToInternet": MessageLookupByLibrary.simpleMessage(
      "Couldn\'t connect to internet.",
    ),
    "customPackage": MessageLookupByLibrary.simpleMessage("Custom package"),
    "customPackageNote": MessageLookupByLibrary.simpleMessage(
      "A package archive you bring: a zip, a URL, a Git repository or one .wasm. It is checked before install.",
    ),
    "darkTheme": MessageLookupByLibrary.simpleMessage("Dark theme"),
    "dataDir": m140,
    "dataflow": MessageLookupByLibrary.simpleMessage("Dataflow"),
    "deauthorizeBrokerNote": MessageLookupByLibrary.simpleMessage(
      "Its rights here are cut now and its next connection waits in quarantine. Its sites stay below it.",
    ),
    "deauthorizeTitle": m141,
    "decideInLinks": MessageLookupByLibrary.simpleMessage("Decide in Links"),
    "decideInLinksNote": MessageLookupByLibrary.simpleMessage(
      "A link in quarantine is approved or rejected in Links › Quarantine.",
    ),
    "decideInSites": MessageLookupByLibrary.simpleMessage("decide in Sites"),
    "deploy": MessageLookupByLibrary.simpleMessage("Deploy"),
    "deployAskMessage": m142,
    "deployAskTitle": MessageLookupByLibrary.simpleMessage("Deploy this flow?"),
    "deployInside": MessageLookupByLibrary.simpleMessage(
      "Go back to the flow to deploy",
    ),
    "deployedByWho": m143,
    "deploying": MessageLookupByLibrary.simpleMessage("Deploying…"),
    "designGallery": MessageLookupByLibrary.simpleMessage("Design gallery"),
    "designGalleryNote": MessageLookupByLibrary.simpleMessage(
      "Every part of the design system (development builds).",
    ),
    "deviceForgetText": MessageLookupByLibrary.simpleMessage(
      "The record goes from the gateway.",
    ),
    "deviceForgetTitle": m144,
    "deviceLine": m145,
    "deviceRemoveText": m146,
    "deviceRemoveTitle": m147,
    "devicesNone": MessageLookupByLibrary.simpleMessage("No devices."),
    "disableUser": MessageLookupByLibrary.simpleMessage("Disable"),
    "disableUserNote": MessageLookupByLibrary.simpleMessage(
      "A disabled user cannot log in; their roles stay.",
    ),
    "discard": MessageLookupByLibrary.simpleMessage("Discard"),
    "discardAll": MessageLookupByLibrary.simpleMessage("Discard all"),
    "discoverFound": m148,
    "discoverLooking": m149,
    "discoverNoneTitle": m150,
    "discoverNothing": MessageLookupByLibrary.simpleMessage("Nothing found"),
    "discoverPanel": MessageLookupByLibrary.simpleMessage(
      "Gateways on this network",
    ),
    "discoverProbed": m151,
    "discoverProbing": m152,
    "doneLeftOutNote": m153,
    "doneNote": MessageLookupByLibrary.simpleMessage(
      "The task is done. Its record keeps the plan and the log.",
    ),
    "doneOnTheDevice": m154,
    "doneOnTheDeviceUpgrade": MessageLookupByLibrary.simpleMessage(
      "Whoever runs the device updates it there; it reconnects with the same certificate.",
    ),
    "downstream": MessageLookupByLibrary.simpleMessage("downstream"),
    "downstreamBroker": MessageLookupByLibrary.simpleMessage(
      "Downstream broker",
    ),
    "downstreamBrokerQuic": MessageLookupByLibrary.simpleMessage(
      "downstream broker · over quic",
    ),
    "draftCopied": MessageLookupByLibrary.simpleMessage("Copied."),
    "draftNote": MessageLookupByLibrary.simpleMessage(
      "The plan still waits for your approval: nothing is sent to anyone. Copy the text and send it yourself.",
    ),
    "draftSaved": MessageLookupByLibrary.simpleMessage("Draft saved"),
    "draftTileNote": MessageLookupByLibrary.simpleMessage(
      "a draft to copy · sends nothing",
    ),
    "draftTitle": MessageLookupByLibrary.simpleMessage("A message to copy"),
    "draftValid": MessageLookupByLibrary.simpleMessage(
      "Draft · valid, not deployed",
    ),
    "drawerHint": MessageLookupByLibrary.simpleMessage(
      "Ask about what you see… (Cmd+Enter)",
    ),
    "drawerSuggests": MessageLookupByLibrary.simpleMessage(
      "The assistant suggests",
    ),
    "drawerTitle": MessageLookupByLibrary.simpleMessage("Assistant"),
    "dropRead": MessageLookupByLibrary.simpleMessage("Read"),
    "dropWrite": MessageLookupByLibrary.simpleMessage("Write"),
    "eachAdd": MessageLookupByLibrary.simpleMessage("Add"),
    "eachAddHint": MessageLookupByLibrary.simpleMessage(
      "Add items, one per line",
    ),
    "eachCopies": m155,
    "eachCopyNext": MessageLookupByLibrary.simpleMessage("Show the next copy"),
    "eachCopyPrevious": MessageLookupByLibrary.simpleMessage(
      "Show the copy before",
    ),
    "eachCopyShown": m156,
    "eachCopyTip": MessageLookupByLibrary.simpleMessage(
      "The block shows this copy: the values of its outputs. A wire you draw from an output reads this copy.",
    ),
    "eachCountTip": m157,
    "eachDangling": m158,
    "eachDropWires": MessageLookupByLibrary.simpleMessage("Remove them"),
    "eachEmpty": MessageLookupByLibrary.simpleMessage(
      "No items yet: no copy is made",
    ),
    "eachInRepeat": MessageLookupByLibrary.simpleMessage(
      "A repeat runs this block. An instance here cannot have a list.",
    ),
    "eachInput": MessageLookupByLibrary.simpleMessage("Item goes to input"),
    "eachInputInValues": m159,
    "eachInputMissing": m160,
    "eachInputNone": MessageLookupByLibrary.simpleMessage("None"),
    "eachInputNote": MessageLookupByLibrary.simpleMessage(
      "This input of the block gets the item as its constant in each copy.",
    ),
    "eachInputReadOnly": m161,
    "eachItemEmpty": MessageLookupByLibrary.simpleMessage(
      "An item cannot be empty",
    ),
    "eachItemIllegal": MessageLookupByLibrary.simpleMessage(
      "Only letters, digits, _ - and . : an item is one segment of a key",
    ),
    "eachItemLong": m162,
    "eachItemNote": m163,
    "eachItemReserved": MessageLookupByLibrary.simpleMessage(
      "An item cannot start with ~",
    ),
    "eachItemTwice": MessageLookupByLibrary.simpleMessage(
      "This item is in the list twice",
    ),
    "eachMoveDown": MessageLookupByLibrary.simpleMessage(
      "Move down: its wires move with it",
    ),
    "eachMoveUp": MessageLookupByLibrary.simpleMessage(
      "Move up: its wires move with it",
    ),
    "eachNested": MessageLookupByLibrary.simpleMessage(
      "This block is used inside a copy of another list. An instance here cannot have a list of its own.",
    ),
    "eachNoCopies": MessageLookupByLibrary.simpleMessage("No items"),
    "eachOffNote": MessageLookupByLibrary.simpleMessage(
      "Makes this block once per item of a list: one copy for each site, device or line.",
    ),
    "eachOnNote": MessageLookupByLibrary.simpleMessage(
      "One copy per item. The number of a copy is the place of its item in the list, from 0. When you move an item, its wires move with it.",
    ),
    "eachRemove": MessageLookupByLibrary.simpleMessage(
      "Remove this item and the wires of its copy",
    ),
    "eachTitle": MessageLookupByLibrary.simpleMessage("Each"),
    "eachTooMany": m164,
    "eachWireDangling": m165,
    "editDataflow": MessageLookupByLibrary.simpleMessage("Edit dataflow"),
    "editDataflowNote": MessageLookupByLibrary.simpleMessage(
      "Open it in the editor; nothing changes until you deploy.",
    ),
    "editGroup": MessageLookupByLibrary.simpleMessage("Edit the group"),
    "editGroupNote": MessageLookupByLibrary.simpleMessage(
      "How and how often its points are recorded.",
    ),
    "editParamsNote": MessageLookupByLibrary.simpleMessage(
      "Stage applies with the other changes; the link restarts with the new revision.",
    ),
    "editParamsOf": m166,
    "enableUser": MessageLookupByLibrary.simpleMessage("Enable"),
    "errAdviceBroker": m167,
    "errAdviceBrokerSaid": MessageLookupByLibrary.simpleMessage(
      "The call reached the broker and it answered no. Check what it names above.",
    ),
    "errAdviceBusy": MessageLookupByLibrary.simpleMessage(
      "Wait a moment and try again.",
    ),
    "errAdviceBusyAuto": MessageLookupByLibrary.simpleMessage(
      "Studio can try again by itself when the broker is ready.",
    ),
    "errAdviceGone": MessageLookupByLibrary.simpleMessage(
      "Someone removed or renamed it after this screen loaded. Refresh to see what is there now.",
    ),
    "errAdviceInput": MessageLookupByLibrary.simpleMessage(
      "Back in the form, correct the values and send again.",
    ),
    "errAdviceInputField": m168,
    "errAdviceReach": MessageLookupByLibrary.simpleMessage(
      "Try again; if it keeps failing, look at the link’s status in Links.",
    ),
    "errAdviceReachLogin": MessageLookupByLibrary.simpleMessage(
      "Log in again: Studio has no session with a gateway.",
    ),
    "errAdviceReport": MessageLookupByLibrary.simpleMessage(
      "Copy the report and send it to us: it holds no values or passwords.",
    ),
    "errAdviceRights": MessageLookupByLibrary.simpleMessage(
      "Ask an administrator for the right, or ask one to do it.",
    ),
    "errAdviceRightsRole": m169,
    "errAdviceStudio": MessageLookupByLibrary.simpleMessage(
      "Try it again; restart Studio if it keeps happening.",
    ),
    "errAdviceUnsupported": MessageLookupByLibrary.simpleMessage(
      "This broker or link does not have this call; it may be older than Studio expects.",
    ),
    "errAgentParamsUnread": MessageLookupByLibrary.simpleMessage(
      "The parameters of the agent link could not be read, so nothing was staged.",
    ),
    "errAssistantNoTask": MessageLookupByLibrary.simpleMessage(
      "The assistant started no task. Check that its API key is set.",
    ),
    "errBackToForm": MessageLookupByLibrary.simpleMessage("Back to the form"),
    "errBackupDigestMismatch": MessageLookupByLibrary.simpleMessage(
      "The file that arrived is not the backup: its SHA-256 is not the one the broker shows. Nothing was saved. Both are in the log.",
    ),
    "errBackupNoDigest": MessageLookupByLibrary.simpleMessage(
      "The broker shows no SHA-256 of this backup, so what arrives cannot be checked. Nothing was saved.",
    ),
    "errCallOn": m170,
    "errCheckNotRun": MessageLookupByLibrary.simpleMessage(
      "The file could not be checked, so the install does not go on. Bring another file.",
    ),
    "errChipStudio": m171,
    "errCopied": MessageLookupByLibrary.simpleMessage("Copied"),
    "errCopyDetails": MessageLookupByLibrary.simpleMessage("Copy details"),
    "errCopyLine": m172,
    "errCopyReport": MessageLookupByLibrary.simpleMessage("Copy report"),
    "errDeedEnableDevice": MessageLookupByLibrary.simpleMessage(
      "turn on unlock with this device",
    ),
    "errDeedLogIn": MessageLookupByLibrary.simpleMessage("log in"),
    "errDeedProbeRange": MessageLookupByLibrary.simpleMessage(
      "probe the address range",
    ),
    "errDeedReadDevices": MessageLookupByLibrary.simpleMessage(
      "read the devices",
    ),
    "errDeedReadMe": MessageLookupByLibrary.simpleMessage("read your account"),
    "errDeedSignOut": MessageLookupByLibrary.simpleMessage(
      "sign out everywhere",
    ),
    "errDetails": MessageLookupByLibrary.simpleMessage("Details"),
    "errDetailsCopied": MessageLookupByLibrary.simpleMessage(
      "The details are on the clipboard.",
    ),
    "errDoDeploy": m173,
    "errDoInstall": m174,
    "errDoList": m175,
    "errDoLogIn": m176,
    "errDoOpen": m177,
    "errDoRead": m178,
    "errDoRemove": m179,
    "errDoRun": m180,
    "errDoSave": m181,
    "errDoStart": m182,
    "errDoStep": m183,
    "errDoStop": m184,
    "errDoWrite": m185,
    "errDoingDeploy": m186,
    "errDoingInstall": m187,
    "errDoingList": m188,
    "errDoingLogIn": m189,
    "errDoingOpen": m190,
    "errDoingRead": m191,
    "errDoingRemove": m192,
    "errDoingRun": m193,
    "errDoingSave": m194,
    "errDoingStart": m195,
    "errDoingStop": m196,
    "errDoingWrite": m197,
    "errEmptyPart": MessageLookupByLibrary.simpleMessage(
      "The broker sent an empty part before the end.",
    ),
    "errFaultMessage": MessageLookupByLibrary.simpleMessage(
      "Something in Studio failed here. This is a fault in Studio, not on the broker; nothing more was sent.",
    ),
    "errFileEndedEarly": m198,
    "errFileNotRead": MessageLookupByLibrary.simpleMessage(
      "This file is not in a form Studio reads, so nothing was sent. The field at fault is in the log.",
    ),
    "errFileNotReadBecause": m199,
    "errFlowDefInvalid": m200,
    "errKindBroker": MessageLookupByLibrary.simpleMessage("broker"),
    "errKindBusy": MessageLookupByLibrary.simpleMessage("busy"),
    "errKindGone": MessageLookupByLibrary.simpleMessage("gone"),
    "errKindInput": MessageLookupByLibrary.simpleMessage("input"),
    "errKindReach": MessageLookupByLibrary.simpleMessage("reach"),
    "errKindRights": MessageLookupByLibrary.simpleMessage("rights"),
    "errKindStudio": MessageLookupByLibrary.simpleMessage("studio"),
    "errLibraryBlockInvalid": m201,
    "errNoAssistant": MessageLookupByLibrary.simpleMessage(
      "There is no assistant link on this site.",
    ),
    "errNoDeviceKey": m202,
    "errNoEditAction": MessageLookupByLibrary.simpleMessage(
      "This node has no edit action.",
    ),
    "errNotConnected": MessageLookupByLibrary.simpleMessage(
      "Studio is not connected to a gateway.",
    ),
    "errNotSettable": MessageLookupByLibrary.simpleMessage(
      "Its meta names no level it can be set at, so nothing was staged.",
    ),
    "errNounDeploy": MessageLookupByLibrary.simpleMessage("the deploy"),
    "errNounInstall": MessageLookupByLibrary.simpleMessage("the install"),
    "errNounList": MessageLookupByLibrary.simpleMessage("the list"),
    "errNounLogIn": MessageLookupByLibrary.simpleMessage("the log-in"),
    "errNounOpen": MessageLookupByLibrary.simpleMessage("the opening"),
    "errNounRead": MessageLookupByLibrary.simpleMessage("the read"),
    "errNounRemove": MessageLookupByLibrary.simpleMessage("the removal"),
    "errNounRun": m203,
    "errNounSave": MessageLookupByLibrary.simpleMessage("the save"),
    "errNounStart": MessageLookupByLibrary.simpleMessage("the start"),
    "errNounStop": MessageLookupByLibrary.simpleMessage("the stop"),
    "errNounWrite": MessageLookupByLibrary.simpleMessage("the write"),
    "errOpenLog": MessageLookupByLibrary.simpleMessage("Open the log"),
    "errPackageHasNoLink": m204,
    "errPortOutOfRange": MessageLookupByLibrary.simpleMessage(
      "The port is 1 to 65535.",
    ),
    "errRefresh": MessageLookupByLibrary.simpleMessage("Refresh"),
    "errReportCopied": MessageLookupByLibrary.simpleMessage(
      "The report is on the clipboard.",
    ),
    "errReportNote": MessageLookupByLibrary.simpleMessage(
      "the stack trace is in the copied report only",
    ),
    "errRowAs": MessageLookupByLibrary.simpleMessage("As"),
    "errRowCall": MessageLookupByLibrary.simpleMessage("Call"),
    "errRowError": MessageLookupByLibrary.simpleMessage("Error"),
    "errRowGateway": MessageLookupByLibrary.simpleMessage("Gateway"),
    "errRowIn": MessageLookupByLibrary.simpleMessage("In"),
    "errRowMessage": MessageLookupByLibrary.simpleMessage("Message"),
    "errRowReport": MessageLookupByLibrary.simpleMessage("Report"),
    "errRowScreen": MessageLookupByLibrary.simpleMessage("Screen"),
    "errRowSite": MessageLookupByLibrary.simpleMessage("Site"),
    "errRowStatus": MessageLookupByLibrary.simpleMessage("Status"),
    "errRowStudio": MessageLookupByLibrary.simpleMessage("Studio"),
    "errRowTime": MessageLookupByLibrary.simpleMessage("Time"),
    "errRunDenied": MessageLookupByLibrary.simpleMessage(
      "You may not run it: this needs write on the flow, and the rights of what the block and the blocks after it act on.",
    ),
    "errRunNoTrigger": MessageLookupByLibrary.simpleMessage(
      "This broker has no trigger action (it needs ADR 0040).",
    ),
    "errRunNotByHand": MessageLookupByLibrary.simpleMessage(
      "This block cannot be run by hand.",
    ),
    "errRunNotRunning": MessageLookupByLibrary.simpleMessage(
      "The flow is not running.",
    ),
    "errSaidBroker": MessageLookupByLibrary.simpleMessage("The broker said"),
    "errSaidNoAnswer": MessageLookupByLibrary.simpleMessage("Studio waited"),
    "errSaidStudio": MessageLookupByLibrary.simpleMessage("What happened"),
    "errSeeAccess": MessageLookupByLibrary.simpleMessage("See my access"),
    "errSignCancelled": MessageLookupByLibrary.simpleMessage(
      "The prompt was cancelled.",
    ),
    "errSignFailed": MessageLookupByLibrary.simpleMessage(
      "The system could not use the device key. The log of Studio says why.",
    ),
    "errSignKeyGone": MessageLookupByLibrary.simpleMessage(
      "The key no longer opens.",
    ),
    "errSignLockedOut": MessageLookupByLibrary.simpleMessage(
      "The system locked the key after too many tries.",
    ),
    "errSignUnavailable": MessageLookupByLibrary.simpleMessage(
      "Biometrics are not available on this computer.",
    ),
    "errSilentReach": m205,
    "errSilentStatus": m206,
    "errStatusLine": m207,
    "errStepBlocked": MessageLookupByLibrary.simpleMessage(
      "This step may not start yet, so nothing was sent. The dialog says what is missing.",
    ),
    "errTaskRecordInvalid": m208,
    "errThingAssistant": MessageLookupByLibrary.simpleMessage("assistant"),
    "errThingBroker": MessageLookupByLibrary.simpleMessage("the broker"),
    "errThingDevice": m209,
    "errThingProfile": MessageLookupByLibrary.simpleMessage("profile"),
    "errThingThis": MessageLookupByLibrary.simpleMessage("this"),
    "errTimeLocal": m210,
    "errTitleBroker": m211,
    "errTitleBrokerNoSite": m212,
    "errTitleBusy": m213,
    "errTitleGone": m214,
    "errTitleHistory": m215,
    "errTitleInput": MessageLookupByLibrary.simpleMessage(
      "The broker refused these parameters",
    ),
    "errTitleInputValue": MessageLookupByLibrary.simpleMessage(
      "The broker refused this value",
    ),
    "errTitleNotConnected": MessageLookupByLibrary.simpleMessage(
      "Studio is not connected to a gateway",
    ),
    "errTitlePlain": MessageLookupByLibrary.simpleMessage(
      "Studio could not finish this",
    ),
    "errTitleReach": m216,
    "errTitleReachNoSite": MessageLookupByLibrary.simpleMessage(
      "The broker did not answer",
    ),
    "errTitleRead": m217,
    "errTitleRights": m218,
    "errTitleStream": m219,
    "errTitleStudio": m220,
    "errTitleUnsupported": m221,
    "errTryAgain": MessageLookupByLibrary.simpleMessage("Try again"),
    "errTryAgainIn": m222,
    "errUnreadableAnswer": MessageLookupByLibrary.simpleMessage(
      "The broker answered in a form this Studio does not read, so nothing was changed here. The field is in the log.",
    ),
    "errUnreadableField": m223,
    "errUnreadableRows": MessageLookupByLibrary.simpleMessage(
      "The broker answered these entries in a form this Studio does not read, so they are not shown. The rest is. The fields are in the log.",
    ),
    "errUserRole": m224,
    "errWhatYouCanDo": MessageLookupByLibrary.simpleMessage("What you can do"),
    "errWriteNote": MessageLookupByLibrary.simpleMessage(
      "A write that timed out may still have been applied. Check the value before you send it again.",
    ),
    "eventNone": MessageLookupByLibrary.simpleMessage("not yet"),
    "eventSends": MessageLookupByLibrary.simpleMessage(
      "An event output. It sends one event each time this happens.",
    ),
    "everySeconds": m225,
    "factAbout": MessageLookupByLibrary.simpleMessage("About"),
    "factAccess": MessageLookupByLibrary.simpleMessage("Access"),
    "factAgent": MessageLookupByLibrary.simpleMessage("Agent"),
    "factAllowConfig": MessageLookupByLibrary.simpleMessage("Config from it"),
    "factAllowFlowConfig": MessageLookupByLibrary.simpleMessage(
      "Config from its flows",
    ),
    "factAskedBy": MessageLookupByLibrary.simpleMessage("Asked by"),
    "factBacklog": MessageLookupByLibrary.simpleMessage("Waiting to be sent"),
    "factBelow": MessageLookupByLibrary.simpleMessage("Below"),
    "factBlocks": MessageLookupByLibrary.simpleMessage("Blocks"),
    "factBranch": MessageLookupByLibrary.simpleMessage("Branch"),
    "factBuild": MessageLookupByLibrary.simpleMessage("Build"),
    "factCanDo": MessageLookupByLibrary.simpleMessage("Can do"),
    "factCategory": MessageLookupByLibrary.simpleMessage("Category"),
    "factCertificate": MessageLookupByLibrary.simpleMessage("Certificate"),
    "factDeployedBy": MessageLookupByLibrary.simpleMessage("Deployed by"),
    "factDevice": MessageLookupByLibrary.simpleMessage("Device"),
    "factError": MessageLookupByLibrary.simpleMessage("Error"),
    "factEvents": MessageLookupByLibrary.simpleMessage("Events"),
    "factFlush": MessageLookupByLibrary.simpleMessage("Flush"),
    "factFrom": MessageLookupByLibrary.simpleMessage("From"),
    "factGrants": MessageLookupByLibrary.simpleMessage("Grants"),
    "factHistory": MessageLookupByLibrary.simpleMessage("History"),
    "factInterval": MessageLookupByLibrary.simpleMessage("Interval"),
    "factKey": MessageLookupByLibrary.simpleMessage("Key"),
    "factKind": MessageLookupByLibrary.simpleMessage("Kind"),
    "factLastSent": MessageLookupByLibrary.simpleMessage("Last sent"),
    "factLink": MessageLookupByLibrary.simpleMessage("Link"),
    "factLive": MessageLookupByLibrary.simpleMessage("Live values"),
    "factLogLevel": MessageLookupByLibrary.simpleMessage("Log level"),
    "factMayWrite": MessageLookupByLibrary.simpleMessage("May write"),
    "factOldest": MessageLookupByLibrary.simpleMessage("Oldest day"),
    "factProblem": MessageLookupByLibrary.simpleMessage("Problem"),
    "factReads": MessageLookupByLibrary.simpleMessage("Reads"),
    "factRecord": MessageLookupByLibrary.simpleMessage("Record"),
    "factRelays": MessageLookupByLibrary.simpleMessage("Relays"),
    "factRestorePoints": MessageLookupByLibrary.simpleMessage("Restore points"),
    "factRowsWritten": MessageLookupByLibrary.simpleMessage("Rows written"),
    "factRunning": MessageLookupByLibrary.simpleMessage("Running"),
    "factRunsAs": MessageLookupByLibrary.simpleMessage("Runs as"),
    "factSeen": MessageLookupByLibrary.simpleMessage("Seen"),
    "factSentTo": MessageLookupByLibrary.simpleMessage("Sent to"),
    "factSince": MessageLookupByLibrary.simpleMessage("Since"),
    "factStarted": MessageLookupByLibrary.simpleMessage("Started"),
    "factStatus": MessageLookupByLibrary.simpleMessage("Status"),
    "factSubject": MessageLookupByLibrary.simpleMessage("Subject"),
    "factTask": MessageLookupByLibrary.simpleMessage("Task"),
    "factTaskState": MessageLookupByLibrary.simpleMessage("State"),
    "factThrough": MessageLookupByLibrary.simpleMessage("Through"),
    "factToday": MessageLookupByLibrary.simpleMessage("Today"),
    "factTree": MessageLookupByLibrary.simpleMessage("Tree"),
    "factUpstreams": MessageLookupByLibrary.simpleMessage("Upstreams"),
    "factValues": MessageLookupByLibrary.simpleMessage("Values"),
    "factVersion": MessageLookupByLibrary.simpleMessage("Version"),
    "factVersionOf": m226,
    "factWrites": MessageLookupByLibrary.simpleMessage("Writes"),
    "failed": MessageLookupByLibrary.simpleMessage("failed"),
    "failedNote": MessageLookupByLibrary.simpleMessage(
      "The task stopped. What was done stays done.",
    ),
    "fatalBody": MessageLookupByLibrary.simpleMessage(
      "The settings it saved on this computer are unreadable, so it cannot tell which gateways you use. Your brokers are not affected: nothing on them depends on Studio.",
    ),
    "fatalFile": MessageLookupByLibrary.simpleMessage("File"),
    "fatalFresh": MessageLookupByLibrary.simpleMessage(
      "Start with fresh settings",
    ),
    "fatalMoveFailed": m227,
    "fatalNote": m228,
    "fatalQuit": MessageLookupByLibrary.simpleMessage("Quit"),
    "fatalTitle": MessageLookupByLibrary.simpleMessage(
      "Studio could not start",
    ),
    "faultBody": MessageLookupByLibrary.simpleMessage(
      "The rest of Studio still works; values and actions elsewhere are not affected.",
    ),
    "faultDrawAgain": MessageLookupByLibrary.simpleMessage("Draw it again"),
    "faultProblem": m229,
    "faultThisPart": MessageLookupByLibrary.simpleMessage("this part"),
    "faultTitle": m230,
    "faultTitleThis": MessageLookupByLibrary.simpleMessage(
      "This part could not be drawn",
    ),
    "faultUncaught": MessageLookupByLibrary.simpleMessage(
      "Studio hit a fault in the background",
    ),
    "fieldAddress": MessageLookupByLibrary.simpleMessage("Address"),
    "fieldArea": MessageLookupByLibrary.simpleMessage("Area"),
    "fieldBit": MessageLookupByLibrary.simpleMessage("Bit"),
    "fieldDataType": MessageLookupByLibrary.simpleMessage("Data type"),
    "fieldNumbered": m231,
    "fieldOffset": MessageLookupByLibrary.simpleMessage("Offset"),
    "fieldPrecision": MessageLookupByLibrary.simpleMessage("Precision"),
    "fieldReadOnlyInput": MessageLookupByLibrary.simpleMessage(
      "Set inside its block only: nothing outside binds this input",
    ),
    "fieldRegisters": MessageLookupByLibrary.simpleMessage("Registers"),
    "fieldScale": MessageLookupByLibrary.simpleMessage("Scale"),
    "fieldUnit": MessageLookupByLibrary.simpleMessage("Unit"),
    "fieldWordAbsoluteChange": MessageLookupByLibrary.simpleMessage(
      "Absolute change",
    ),
    "fieldWordAlive": MessageLookupByLibrary.simpleMessage("Alive"),
    "fieldWordAllowBadQuality": MessageLookupByLibrary.simpleMessage(
      "Allow bad quality",
    ),
    "fieldWordAutoRun": MessageLookupByLibrary.simpleMessage("Auto run"),
    "fieldWordAverage": MessageLookupByLibrary.simpleMessage("Average"),
    "fieldWordCaseOf": MessageLookupByLibrary.simpleMessage("Case"),
    "fieldWordCount": MessageLookupByLibrary.simpleMessage("Count"),
    "fieldWordDelayMs": MessageLookupByLibrary.simpleMessage("Delay (ms)"),
    "fieldWordDelimiter": MessageLookupByLibrary.simpleMessage("Delimiter"),
    "fieldWordEvery": MessageLookupByLibrary.simpleMessage("Every"),
    "fieldWordExpression": MessageLookupByLibrary.simpleMessage("Expression"),
    "fieldWordFactor": MessageLookupByLibrary.simpleMessage("Factor"),
    "fieldWordFunction": MessageLookupByLibrary.simpleMessage("Function"),
    "fieldWordInput": MessageLookupByLibrary.simpleMessage("Input"),
    "fieldWordInputOutOfRange": MessageLookupByLibrary.simpleMessage(
      "Input out of range",
    ),
    "fieldWordIntervalS": MessageLookupByLibrary.simpleMessage("Interval (s)"),
    "fieldWordMaxSamples": MessageLookupByLibrary.simpleMessage("Max samples"),
    "fieldWordMemoryMb": MessageLookupByLibrary.simpleMessage("Memory (MB)"),
    "fieldWordMessage": MessageLookupByLibrary.simpleMessage("Message"),
    "fieldWordMeta": MessageLookupByLibrary.simpleMessage("Meta"),
    "fieldWordNode": MessageLookupByLibrary.simpleMessage("Node"),
    "fieldWordOffset": MessageLookupByLibrary.simpleMessage("Offset"),
    "fieldWordOperation": MessageLookupByLibrary.simpleMessage("Operation"),
    "fieldWordOrder": MessageLookupByLibrary.simpleMessage("Word order"),
    "fieldWordOutput": MessageLookupByLibrary.simpleMessage("Output"),
    "fieldWordPercentChange": MessageLookupByLibrary.simpleMessage(
      "Percent change",
    ),
    "fieldWordPeriodMs": MessageLookupByLibrary.simpleMessage("Period (ms)"),
    "fieldWordPoint": MessageLookupByLibrary.simpleMessage("Point"),
    "fieldWordQuietTimeMs": MessageLookupByLibrary.simpleMessage(
      "Quiet time (ms)",
    ),
    "fieldWordResetMode": MessageLookupByLibrary.simpleMessage("Reset mode"),
    "fieldWordResult": MessageLookupByLibrary.simpleMessage("Result"),
    "fieldWordRunOn": MessageLookupByLibrary.simpleMessage("Run on"),
    "fieldWordRunOnStart": MessageLookupByLibrary.simpleMessage("Run on start"),
    "fieldWordRunWhen": MessageLookupByLibrary.simpleMessage("Run when"),
    "fieldWordScope": MessageLookupByLibrary.simpleMessage("Scope"),
    "fieldWordThen": MessageLookupByLibrary.simpleMessage("Then"),
    "fieldWordTrigger": MessageLookupByLibrary.simpleMessage("Trigger"),
    "fieldWordValue": MessageLookupByLibrary.simpleMessage("Value"),
    "fieldWordValueName": MessageLookupByLibrary.simpleMessage("Value name"),
    "fieldWordWriteOn": MessageLookupByLibrary.simpleMessage("Write on"),
    "fieldWritable": MessageLookupByLibrary.simpleMessage("Writable"),
    "fieldWritableByMaster": MessageLookupByLibrary.simpleMessage(
      "Writable by the master",
    ),
    "filter": MessageLookupByLibrary.simpleMessage("Filter"),
    "filterPoints": MessageLookupByLibrary.simpleMessage("Filter points"),
    "findBlock": MessageLookupByLibrary.simpleMessage("Find a block"),
    "findInTree": MessageLookupByLibrary.simpleMessage(
      "Find a point or action",
    ),
    "findOnNetwork": MessageLookupByLibrary.simpleMessage(
      "Find on this network",
    ),
    "firesAtDeploy": MessageLookupByLibrary.simpleMessage("fires at deploy"),
    "firesAtDeployNote": MessageLookupByLibrary.simpleMessage(
      "A parameter sends its value when the flow starts, so this writes at every deploy.",
    ),
    "firesAtStartNote": MessageLookupByLibrary.simpleMessage(
      "This field sends its value when the flow starts, so this wire writes at every deploy.",
    ),
    "firstSeen": m232,
    "fixFirst": MessageLookupByLibrary.simpleMessage(
      "The draft does not validate.",
    ),
    "fixReplaces": MessageLookupByLibrary.simpleMessage("replaces this plan"),
    "fixReplacesModeUnknown": MessageLookupByLibrary.simpleMessage(
      "replaces this plan; who approves is not known, so the new plan\'s write steps may run without a person",
    ),
    "fixReplacesNoPerson": m233,
    "flowBack": MessageLookupByLibrary.simpleMessage("Back"),
    "flowCopy": m234,
    "flowCopyLabelled": m235,
    "flowDeployed": m236,
    "flowError": m237,
    "flowName": MessageLookupByLibrary.simpleMessage("Flow id"),
    "flowPipeline": MessageLookupByLibrary.simpleMessage("Pipeline"),
    "flowPipelineHint": MessageLookupByLibrary.simpleMessage(
      "Click a step to select its block on the canvas · earlier runs are in the broker log",
    ),
    "flowPipelineNone": MessageLookupByLibrary.simpleMessage(
      "This flow has no steps",
    ),
    "flowPipelineOpen": MessageLookupByLibrary.simpleMessage("Pipeline"),
    "flowProblemUnknown": MessageLookupByLibrary.simpleMessage("error"),
    "flowPropertiesNote": MessageLookupByLibrary.simpleMessage(
      "Every field has a value, an input and an output. Type a value, or drag from any output onto it to bind.",
    ),
    "flowPropertiesNote2": MessageLookupByLibrary.simpleMessage(
      "A bound field shows the value that comes in; its wire and source light when you point at it. The link icon goes to the source or unbinds.",
    ),
    "flowRow": m238,
    "flowRowLabelled": m239,
    "flowRunIdle": MessageLookupByLibrary.simpleMessage("Not run yet"),
    "flowRunNumber": m240,
    "flowStateUnread": MessageLookupByLibrary.simpleMessage("state not read"),
    "flowStepCancelled": MessageLookupByLibrary.simpleMessage("Cancelled"),
    "flowStepCount": m241,
    "flowStepDone": MessageLookupByLibrary.simpleMessage("Done"),
    "flowStepFailed": MessageLookupByLibrary.simpleMessage("Failed"),
    "flowStepFailedCount": m242,
    "flowStepPending": MessageLookupByLibrary.simpleMessage("Pending"),
    "flowStepRunning": MessageLookupByLibrary.simpleMessage("Running"),
    "flowStepsCount": m243,
    "flowStopped": m244,
    "flowVersion": m245,
    "flowsFooter": MessageLookupByLibrary.simpleMessage(
      "A deploy needs config on dataflows; the gateway adds your proofs for each target. Viewers can open a flow and only look.",
    ),
    "flowsOn": m246,
    "flowsSubtitle": MessageLookupByLibrary.simpleMessage(
      "Each flow runs in the broker. You edit a draft; nothing changes until you deploy it.",
    ),
    "fmBlocks": m247,
    "fmBound": MessageLookupByLibrary.simpleMessage("bound"),
    "fmCanvas": MessageLookupByLibrary.simpleMessage("Canvas"),
    "fmCreateCustom": MessageLookupByLibrary.simpleMessage(
      "Create custom block…",
    ),
    "fmEditCustom": MessageLookupByLibrary.simpleMessage("Edit custom block"),
    "fmFields": MessageLookupByLibrary.simpleMessage("Fields"),
    "fmFieldsTitle": MessageLookupByLibrary.simpleMessage(
      "Fields on the block",
    ),
    "fmNeedsBroker": MessageLookupByLibrary.simpleMessage(
      "This broker has no custom blocks (its flow engine is older than ADR 0040)",
    ),
    "fmNeedsEngine": MessageLookupByLibrary.simpleMessage(
      "Needs custom blocks in the engine",
    ),
    "fmNotCustom": MessageLookupByLibrary.simpleMessage("Not a custom block"),
    "fmNothingSelected": MessageLookupByLibrary.simpleMessage(
      "Select a block first",
    ),
    "fmNothingToRedo": MessageLookupByLibrary.simpleMessage("Nothing to redo"),
    "fmNothingToUndo": MessageLookupByLibrary.simpleMessage("Nothing to undo"),
    "fmTidy": MessageLookupByLibrary.simpleMessage("Tidy up"),
    "fmUnpin": MessageLookupByLibrary.simpleMessage("Unpin from block"),
    "fmUnpinField": m248,
    "followNeeds": MessageLookupByLibrary.simpleMessage(
      "only the asker of this task, or config on the agent link, can follow it up",
    ),
    "followUpAsk": m249,
    "followUpLeftOut": MessageLookupByLibrary.simpleMessage(
      "Ask for the steps left out",
    ),
    "followUpTileNote": MessageLookupByLibrary.simpleMessage(
      "a new ask that follows this task",
    ),
    "formLinear": MessageLookupByLibrary.simpleMessage("k × in + b"),
    "formRange": MessageLookupByLibrary.simpleMessage("Range"),
    "foundBad": MessageLookupByLibrary.simpleMessage("bad now"),
    "foundGood": MessageLookupByLibrary.simpleMessage("good now"),
    "foundNoValue": MessageLookupByLibrary.simpleMessage("no value read"),
    "foundNote": MessageLookupByLibrary.simpleMessage(
      "The words are the assistant\'s. Each mark is the node\'s live value now, read with your rights.",
    ),
    "foundRefusedExpired": m250,
    "foundRefusedInvalid": m251,
    "foundRefusedLimit": m252,
    "foundRefusedOutside": m253,
    "foundRefusedUnknown": m254,
    "foundTitle": MessageLookupByLibrary.simpleMessage(
      "What I found · read only",
    ),
    "foundUncertain": MessageLookupByLibrary.simpleMessage("uncertain now"),
    "fromBackup": MessageLookupByLibrary.simpleMessage("From a backup"),
    "fromBackupNote": MessageLookupByLibrary.simpleMessage(
      "A link backup (.wyrm-link) made by Back up… on a link: its settings, private data and package. It comes back under its own id or a new one.",
    ),
    "fromTheOfficialList": MessageLookupByLibrary.simpleMessage(
      "From the official list",
    ),
    "gateway": MessageLookupByLibrary.simpleMessage("Gateway"),
    "gatewayAnswered": m255,
    "gatewayHasCredentials": MessageLookupByLibrary.simpleMessage(
      "Enter the user and the password in their own fields, not in the address.",
    ),
    "gatewayNoAnswer": m256,
    "gatewayUrl": MessageLookupByLibrary.simpleMessage("Gateway URL"),
    "gatewayUrlHint": MessageLookupByLibrary.simpleMessage(
      "http://host:8445, or several separated by commas",
    ),
    "gatewayUser": MessageLookupByLibrary.simpleMessage("Gateway user"),
    "gitRef": MessageLookupByLibrary.simpleMessage("Ref"),
    "gitRepository": MessageLookupByLibrary.simpleMessage(
      "Git repository (HTTPS)",
    ),
    "goTo": m257,
    "goToSource": MessageLookupByLibrary.simpleMessage("Go to source"),
    "goUp": MessageLookupByLibrary.simpleMessage("Go up"),
    "grantFor": m258,
    "grantLevel": MessageLookupByLibrary.simpleMessage("Level"),
    "grantPath": MessageLookupByLibrary.simpleMessage("Key or pattern"),
    "grantPathAbout": m259,
    "groupBackup": MessageLookupByLibrary.simpleMessage("Backup"),
    "groupChange": MessageLookupByLibrary.simpleMessage("Change"),
    "groupDevices": MessageLookupByLibrary.simpleMessage("Devices"),
    "groupOnTheDevice": MessageLookupByLibrary.simpleMessage(
      "Done on the device, not here",
    ),
    "groupRemove": MessageLookupByLibrary.simpleMessage("Remove"),
    "groupRun": MessageLookupByLibrary.simpleMessage("Run"),
    "groupVersion": MessageLookupByLibrary.simpleMessage("Version"),
    "groupWork": MessageLookupByLibrary.simpleMessage("Work with it"),
    "groupYouControl": MessageLookupByLibrary.simpleMessage(
      "What you control here",
    ),
    "grpArguments": MessageLookupByLibrary.simpleMessage("Arguments"),
    "grpBehaviour": MessageLookupByLibrary.simpleMessage("Behaviour"),
    "grpEvents": MessageLookupByLibrary.simpleMessage("Events"),
    "grpState": MessageLookupByLibrary.simpleMessage("State"),
    "grpTarget": MessageLookupByLibrary.simpleMessage("Target"),
    "heroHeadline1": MessageLookupByLibrary.simpleMessage(
      "Every device, link and site",
    ),
    "heroHeadline2": MessageLookupByLibrary.simpleMessage(
      "in one living tree.",
    ),
    "heroLead": MessageLookupByLibrary.simpleMessage(
      "Browse what your brokers hold, add links, let devices in, connect sites and build flows. Nothing changes until you apply it.",
    ),
    "hideArgs": MessageLookupByLibrary.simpleMessage("Hide arguments"),
    "hidePassword": MessageLookupByLibrary.simpleMessage("Hide password"),
    "hideSteps": MessageLookupByLibrary.simpleMessage("Hide steps"),
    "hintAwaiting": MessageLookupByLibrary.simpleMessage(
      "Ask to change the plan, e.g. “skip step 4”…",
    ),
    "hintDone": MessageLookupByLibrary.simpleMessage("What next?"),
    "hintFailed": m260,
    "hintPlanning": MessageLookupByLibrary.simpleMessage(
      "Answer, or ask something else…",
    ),
    "hintRunning": MessageLookupByLibrary.simpleMessage(
      "You can write while it runs…",
    ),
    "historianKeep": m261,
    "historianSeries": m262,
    "historianSize": m263,
    "historyFooter": MessageLookupByLibrary.simpleMessage(
      "Sync links read the historian\'s change journal, so nothing is lost while a database is down.",
    ),
    "historyOf": m264,
    "historyRange1h": MessageLookupByLibrary.simpleMessage("1 h"),
    "historyRange24h": MessageLookupByLibrary.simpleMessage("24 h"),
    "historyRange30d": MessageLookupByLibrary.simpleMessage("30 d"),
    "historyRange7d": MessageLookupByLibrary.simpleMessage("7 d"),
    "historyUnavailable": MessageLookupByLibrary.simpleMessage(
      "history unavailable",
    ),
    "historyUnavailableTip": m265,
    "holdUnknown": MessageLookupByLibrary.simpleMessage(
      "Hold unknown connections here",
    ),
    "holdUnknownNote": MessageLookupByLibrary.simpleMessage(
      "Off (with Allow all links off too): unknown certificates are ignored.",
    ),
    "hostsWithStandby": m266,
    "howItRunsThere": MessageLookupByLibrary.simpleMessage("How it runs there"),
    "importPoints": MessageLookupByLibrary.simpleMessage(
      "Import CSV or DSA tree",
    ),
    "inputsCount": m267,
    "insAction": MessageLookupByLibrary.simpleMessage("Action"),
    "insBroker": MessageLookupByLibrary.simpleMessage("Broker"),
    "insConnection": MessageLookupByLibrary.simpleMessage("Connection"),
    "insDevice": MessageLookupByLibrary.simpleMessage("Device"),
    "insFolder": MessageLookupByLibrary.simpleMessage("Folder"),
    "insLink": MessageLookupByLibrary.simpleMessage("Link"),
    "insNode": MessageLookupByLibrary.simpleMessage("Node"),
    "insPoint": MessageLookupByLibrary.simpleMessage("Point"),
    "insStorage": MessageLookupByLibrary.simpleMessage("Storage"),
    "install": MessageLookupByLibrary.simpleMessage("Install"),
    "installNoWords": MessageLookupByLibrary.simpleMessage(
      "The broker gave no reason.",
    ),
    "installRailNote": MessageLookupByLibrary.simpleMessage(
      "Installing needs config on sys (the admin role). Nothing is installed before you press Install.",
    ),
    "installReadsNothing": m268,
    "installedOn": m269,
    "instancesInFlow": m270,
    "invalidGatewayUrl": MessageLookupByLibrary.simpleMessage(
      "Not a gateway URL (http:// or https:// and a host)",
    ),
    "issue": MessageLookupByLibrary.simpleMessage("Issue"),
    "keyCopied": MessageLookupByLibrary.simpleMessage("Key copied"),
    "keysCopied": m271,
    "kindAction": MessageLookupByLibrary.simpleMessage("Action"),
    "kindBlockPorts": MessageLookupByLibrary.simpleMessage("Custom block"),
    "kindBroker": MessageLookupByLibrary.simpleMessage("broker"),
    "kindConnection": MessageLookupByLibrary.simpleMessage("connection"),
    "kindDataflow": MessageLookupByLibrary.simpleMessage("dataflow"),
    "kindDevice": MessageLookupByLibrary.simpleMessage("device"),
    "kindFlow": MessageLookupByLibrary.simpleMessage("Flow"),
    "kindFolder": MessageLookupByLibrary.simpleMessage("folder"),
    "kindLink": MessageLookupByLibrary.simpleMessage("link"),
    "kindLogic": MessageLookupByLibrary.simpleMessage("Logic block"),
    "kindMyBlock": MessageLookupByLibrary.simpleMessage("My block"),
    "kindNode": MessageLookupByLibrary.simpleMessage("node"),
    "kindSink": MessageLookupByLibrary.simpleMessage("Sink"),
    "kindStorage": MessageLookupByLibrary.simpleMessage("storage"),
    "kindTreeNode": MessageLookupByLibrary.simpleMessage("Tree node"),
    "lag": m272,
    "languageName": MessageLookupByLibrary.simpleMessage("English"),
    "lastRead": m273,
    "legendCommands": MessageLookupByLibrary.simpleMessage("commands"),
    "legendConnected": MessageLookupByLibrary.simpleMessage("connected"),
    "legendFree": MessageLookupByLibrary.simpleMessage("free field"),
    "legendNote": MessageLookupByLibrary.simpleMessage(
      "The animation is decoration; it stops when the system asks for less motion.",
    ),
    "legendOffline": MessageLookupByLibrary.simpleMessage("offline"),
    "legendOutput": MessageLookupByLibrary.simpleMessage("output"),
    "legendReadOnly": MessageLookupByLibrary.simpleMessage(
      "no left port = read-only point",
    ),
    "legendReads": MessageLookupByLibrary.simpleMessage("reads a value"),
    "legendValues": MessageLookupByLibrary.simpleMessage("values flowing"),
    "legendWaiting": MessageLookupByLibrary.simpleMessage(
      "waiting in quarantine",
    ),
    "legendWrites": MessageLookupByLibrary.simpleMessage("writes to a device"),
    "letItIn": MessageLookupByLibrary.simpleMessage("Let it in"),
    "letOthersIn": MessageLookupByLibrary.simpleMessage("Let others in"),
    "letTheBrokerIn": MessageLookupByLibrary.simpleMessage("Let the broker in"),
    "levelConfig": MessageLookupByLibrary.simpleMessage("config"),
    "levelList": MessageLookupByLibrary.simpleMessage("list"),
    "levelNone": MessageLookupByLibrary.simpleMessage("none"),
    "levelRead": MessageLookupByLibrary.simpleMessage("read"),
    "levelWrite": MessageLookupByLibrary.simpleMessage("write"),
    "lightTheme": MessageLookupByLibrary.simpleMessage("Light theme"),
    "linkCategoryApps": MessageLookupByLibrary.simpleMessage("Apps"),
    "linkCategoryEquipment": MessageLookupByLibrary.simpleMessage("Equipment"),
    "linkCategoryFileStores": MessageLookupByLibrary.simpleMessage(
      "File stores",
    ),
    "linkCategoryHistorySync": MessageLookupByLibrary.simpleMessage(
      "History sync",
    ),
    "linkCategoryMessaging": MessageLookupByLibrary.simpleMessage("Messaging"),
    "linkCategoryPackages": MessageLookupByLibrary.simpleMessage("Packages"),
    "linkCategoryPlatforms": MessageLookupByLibrary.simpleMessage("Platforms"),
    "linkCategoryTest": MessageLookupByLibrary.simpleMessage("Test"),
    "linkGroupDevices": MessageLookupByLibrary.simpleMessage("Devices"),
    "linkGroupOutputs": MessageLookupByLibrary.simpleMessage("Outputs"),
    "linkGroupSiteServices": MessageLookupByLibrary.simpleMessage(
      "Site services",
    ),
    "linkName": MessageLookupByLibrary.simpleMessage("Link name"),
    "linkOverTls": MessageLookupByLibrary.simpleMessage("link · over tls"),
    "linkSummaryAgent": MessageLookupByLibrary.simpleMessage(
      "Plans changes for a person to approve",
    ),
    "linkSummaryAlarm": MessageLookupByLibrary.simpleMessage(
      "Alarm classes, records and acknowledgement",
    ),
    "linkSummaryBacnet": MessageLookupByLibrary.simpleMessage(
      "Who-Is/I-Am, RPM, BBMD, routed devices",
    ),
    "linkSummaryDlms": MessageLookupByLibrary.simpleMessage(
      "Electricity meters",
    ),
    "linkSummaryDql": MessageLookupByLibrary.simpleMessage(
      "Tables from the tree, as DSA queries",
    ),
    "linkSummaryDynamodb": MessageLookupByLibrary.simpleMessage(
      "History rows with a TTL",
    ),
    "linkSummaryGdrive": MessageLookupByLibrary.simpleMessage(
      "A folder or a shared drive",
    ),
    "linkSummaryHttp": MessageLookupByLibrary.simpleMessage(
      "JSON APIs polled on a schedule",
    ),
    "linkSummaryInfluxdb": MessageLookupByLibrary.simpleMessage(
      "Line protocol, tags site and key",
    ),
    "linkSummaryLocalfs": MessageLookupByLibrary.simpleMessage(
      "A directory of the host, USB/SD or a mount",
    ),
    "linkSummaryMock": MessageLookupByLibrary.simpleMessage(
      "Generated points for tests and benchmarks",
    ),
    "linkSummaryMockdev": MessageLookupByLibrary.simpleMessage(
      "A simulated device on the driver framework",
    ),
    "linkSummaryModbus": MessageLookupByLibrary.simpleMessage(
      "TCP, RTU over TCP, serial RTU · master and slave",
    ),
    "linkSummaryMongodb": MessageLookupByLibrary.simpleMessage(
      "History rows as documents",
    ),
    "linkSummaryMqtt": MessageLookupByLibrary.simpleMessage("Topics as points"),
    "linkSummaryMysql": MessageLookupByLibrary.simpleMessage(
      "History rows as an upsert per batch",
    ),
    "linkSummaryOpcua": MessageLookupByLibrary.simpleMessage(
      "Nodes of OPC UA servers as points",
    ),
    "linkSummaryPostgres": MessageLookupByLibrary.simpleMessage(
      "Sends the historian’s journal to a database",
    ),
    "linkSummaryPrometheus": MessageLookupByLibrary.simpleMessage(
      "Scrapes exporters into points",
    ),
    "linkSummaryS3": MessageLookupByLibrary.simpleMessage(
      "A bucket as a tree of folders and files",
    ),
    "linkSummaryS7": MessageLookupByLibrary.simpleMessage(
      "S7-300/400/1200/1500 over ISO-on-TCP",
    ),
    "linkSummaryScheduler": MessageLookupByLibrary.simpleMessage(
      "Weekly schedules and special days",
    ),
    "linkSummarySnmp": MessageLookupByLibrary.simpleMessage(
      "v2c and v3 agents",
    ),
    "linkSummaryUplinkAws": MessageLookupByLibrary.simpleMessage(
      "Live values to AWS IoT Core over HTTPS",
    ),
    "linkSummaryUplinkAzure": MessageLookupByLibrary.simpleMessage(
      "Live values to Azure IoT Hub as a device",
    ),
    "linkSummaryUplinkHomeassistant": MessageLookupByLibrary.simpleMessage(
      "Live values to Home Assistant; commands back if asked",
    ),
    "linkSummaryUplinkMqtt": MessageLookupByLibrary.simpleMessage(
      "Live values to an MQTT broker as a Unified Namespace",
    ),
    "linkSummaryUplinkSparkplug": MessageLookupByLibrary.simpleMessage(
      "Live values to a Sparkplug B host: births, data and rebirth",
    ),
    "linkSummaryUplinkThingsboard": MessageLookupByLibrary.simpleMessage(
      "Live values to ThingsBoard through its gateway API",
    ),
    "linkSummaryWebdav": MessageLookupByLibrary.simpleMessage(
      "Nextcloud, ownCloud and other WebDAV servers",
    ),
    "linkTitleAgent": MessageLookupByLibrary.simpleMessage("Assistant agent"),
    "linkTitleAlarm": MessageLookupByLibrary.simpleMessage("Alarms"),
    "linkTitleBacnet": MessageLookupByLibrary.simpleMessage("BACnet/IP"),
    "linkTitleDlms": MessageLookupByLibrary.simpleMessage("DLMS/COSEM"),
    "linkTitleDql": MessageLookupByLibrary.simpleMessage("DQL queries"),
    "linkTitleDynamodb": MessageLookupByLibrary.simpleMessage("DynamoDB"),
    "linkTitleGdrive": MessageLookupByLibrary.simpleMessage("Google Drive"),
    "linkTitleHttp": MessageLookupByLibrary.simpleMessage("HTTP / REST"),
    "linkTitleInfluxdb": MessageLookupByLibrary.simpleMessage(
      "InfluxDB 2.x / 3.x",
    ),
    "linkTitleLocalfs": MessageLookupByLibrary.simpleMessage("Local folder"),
    "linkTitleMock": MessageLookupByLibrary.simpleMessage("Mock"),
    "linkTitleMockdev": MessageLookupByLibrary.simpleMessage("Mock device"),
    "linkTitleModbus": MessageLookupByLibrary.simpleMessage("Modbus"),
    "linkTitleMongodb": MessageLookupByLibrary.simpleMessage("MongoDB"),
    "linkTitleMqtt": MessageLookupByLibrary.simpleMessage("MQTT"),
    "linkTitleMysql": MessageLookupByLibrary.simpleMessage("MySQL / MariaDB"),
    "linkTitleOpcua": MessageLookupByLibrary.simpleMessage("OPC UA client"),
    "linkTitlePostgres": MessageLookupByLibrary.simpleMessage(
      "PostgreSQL / TimescaleDB",
    ),
    "linkTitlePrometheus": MessageLookupByLibrary.simpleMessage("Prometheus"),
    "linkTitleS3": MessageLookupByLibrary.simpleMessage("S3 and compatibles"),
    "linkTitleS7": MessageLookupByLibrary.simpleMessage("Siemens S7"),
    "linkTitleScheduler": MessageLookupByLibrary.simpleMessage("Scheduler"),
    "linkTitleSnmp": MessageLookupByLibrary.simpleMessage("SNMP"),
    "linkTitleUplinkAws": MessageLookupByLibrary.simpleMessage("AWS IoT Core"),
    "linkTitleUplinkAzure": MessageLookupByLibrary.simpleMessage(
      "Azure IoT Hub",
    ),
    "linkTitleUplinkHomeassistant": MessageLookupByLibrary.simpleMessage(
      "Home Assistant",
    ),
    "linkTitleUplinkMqtt": MessageLookupByLibrary.simpleMessage("MQTT (UNS)"),
    "linkTitleUplinkSparkplug": MessageLookupByLibrary.simpleMessage(
      "Sparkplug B",
    ),
    "linkTitleUplinkThingsboard": MessageLookupByLibrary.simpleMessage(
      "ThingsBoard",
    ),
    "linkTitleWebdav": MessageLookupByLibrary.simpleMessage("WebDAV"),
    "linkTwoWay": MessageLookupByLibrary.simpleMessage("two-way"),
    "linksAlready": m274,
    "linksCount": m275,
    "linksLocalNote": m276,
    "linksOn": m277,
    "linksQuarantineNote": MessageLookupByLibrary.simpleMessage(
      "Connections with a certificate from this site that no link is set up for. They can read and write nothing until you approve them.",
    ),
    "linksRemoteNote": MessageLookupByLibrary.simpleMessage(
      "They run on their own machines and connect with a certificate from this site. You decide what they may reach and whether they may stay; the device itself is updated where it runs.",
    ),
    "linksSubtitle": MessageLookupByLibrary.simpleMessage(
      "Links that run on this broker you manage fully. Links on other devices you only let in, limit or cut off.",
    ),
    "listAnd": m278,
    "listFailedTip": m279,
    "listOr": m280,
    "liveRefused": MessageLookupByLibrary.simpleMessage(
      "You cannot read every source and target of this flow",
    ),
    "loading": MessageLookupByLibrary.simpleMessage("Loading…"),
    "lockKept": m281,
    "lockRefused": m282,
    "lockSsoStarting": m283,
    "lockSsoWaiting": m284,
    "lockText": m285,
    "lockTitle": MessageLookupByLibrary.simpleMessage("Studio is locked"),
    "lockUnlock": MessageLookupByLibrary.simpleMessage("Unlock"),
    "lockWrongPassword": MessageLookupByLibrary.simpleMessage(
      "The password is wrong.",
    ),
    "logEmpty": MessageLookupByLibrary.simpleMessage("No lines."),
    "logIn": MessageLookupByLibrary.simpleMessage("Log in"),
    "logInLead": MessageLookupByLibrary.simpleMessage(
      "to a broker’s gateway. Your role there decides what you can change.",
    ),
    "logInSubtitle": MessageLookupByLibrary.simpleMessage(
      "Sign in to a WYRM gateway.",
    ),
    "logOf": m286,
    "logOut": MessageLookupByLibrary.simpleMessage("Log out"),
    "logTypeAllData": MessageLookupByLibrary.simpleMessage("All Data"),
    "logTypeInterval": MessageLookupByLibrary.simpleMessage("Interval"),
    "logTypeNone": MessageLookupByLibrary.simpleMessage("None"),
    "logTypeOther": m287,
    "logTypePointChange": MessageLookupByLibrary.simpleMessage("Point Change"),
    "lookAgain": MessageLookupByLibrary.simpleMessage("Look again"),
    "mAclDenials": MessageLookupByLibrary.simpleMessage("ACL denials"),
    "mAuditRecords": MessageLookupByLibrary.simpleMessage("Audit records"),
    "mFreeDisk": MessageLookupByLibrary.simpleMessage("Free disk"),
    "mInQuarantine": MessageLookupByLibrary.simpleMessage("In quarantine"),
    "mLinksConnected": MessageLookupByLibrary.simpleMessage("Links connected"),
    "mMemory": MessageLookupByLibrary.simpleMessage("Memory"),
    "mSessions": MessageLookupByLibrary.simpleMessage("Sessions"),
    "mStandby": MessageLookupByLibrary.simpleMessage("Standby"),
    "mUpDown": MessageLookupByLibrary.simpleMessage("Upstreams / below"),
    "manifest": MessageLookupByLibrary.simpleMessage("Manifest"),
    "mayDoEditNote": MessageLookupByLibrary.simpleMessage(
      "These are params of the agent link (needs config). A pick is staged and runs when you apply it in Review. Changing where the key is sent deletes the key; enter it again after.",
    ),
    "mayDoModes": MessageLookupByLibrary.simpleMessage("Who approves"),
    "mayDoNote": MessageLookupByLibrary.simpleMessage(
      "These are the agent link\'s own settings. Change them in Links › Edit params.",
    ),
    "mbBackFirst": MessageLookupByLibrary.simpleMessage(
      "Go back to the flow first",
    ),
    "mbDelete": MessageLookupByLibrary.simpleMessage("Delete"),
    "mbEdit": MessageLookupByLibrary.simpleMessage("Edit custom block"),
    "mbInUse": m288,
    "mbInsideItself": MessageLookupByLibrary.simpleMessage(
      "A block cannot contain itself",
    ),
    "mbLibraryBusy": MessageLookupByLibrary.simpleMessage(
      "Waiting for the library to answer",
    ),
    "mbNotInLibrary": MessageLookupByLibrary.simpleMessage(
      "The library has no block of this name",
    ),
    "mbRemoveLibrary": MessageLookupByLibrary.simpleMessage(
      "Delete from library",
    ),
    "mbRename": MessageLookupByLibrary.simpleMessage("Rename"),
    "mbSameVersion": MessageLookupByLibrary.simpleMessage(
      "The flow has the library\'s version",
    ),
    "mbSave": MessageLookupByLibrary.simpleMessage("Save to library"),
    "mbUpdate": MessageLookupByLibrary.simpleMessage("Update from library"),
    "mbUpdateTo": m289,
    "mbUsed": m290,
    "mbVersion": m291,
    "menuLanguage": MessageLookupByLibrary.simpleMessage("Language"),
    "menuOther": MessageLookupByLibrary.simpleMessage("Other"),
    "menuSubtitle": m292,
    "menuTheme": MessageLookupByLibrary.simpleMessage("Theme"),
    "messagesPerSecond": MessageLookupByLibrary.simpleMessage(
      "Router messages per second",
    ),
    "metaFailedTip": m293,
    "modeConfig": MessageLookupByLibrary.simpleMessage("Only config steps"),
    "modeConfigDetail": MessageLookupByLibrary.simpleMessage(
      "Write steps run at once with the agent\'s own key; config steps wait for a person.",
    ),
    "modeEmbedded": MessageLookupByLibrary.simpleMessage("Embedded"),
    "modeEmbeddedNote": MessageLookupByLibrary.simpleMessage(
      "Inside the broker: the lightest; it stops when the broker stops.",
    ),
    "modeExternal": MessageLookupByLibrary.simpleMessage("External"),
    "modeExternalNote": MessageLookupByLibrary.simpleMessage(
      "On another machine: it connects with a certificate from this site.",
    ),
    "modeNever": MessageLookupByLibrary.simpleMessage(
      "Never — write steps run at once; config steps still wait for a person",
    ),
    "modeNeverDetail": MessageLookupByLibrary.simpleMessage(
      "The agent runs config steps only with a person\'s token, as in “Only config steps”. Text in the tree can steer the plan.",
    ),
    "modeProcess": MessageLookupByLibrary.simpleMessage("Process"),
    "modeProcessNote": MessageLookupByLibrary.simpleMessage(
      "Its own process on this host, watched and restarted by the broker.",
    ),
    "modeUnknown": MessageLookupByLibrary.simpleMessage("Not known"),
    "modeUnknownCaution": MessageLookupByLibrary.simpleMessage(
      "Who approves is not known (the agent\'s settings could not be read): the plan of a pick may run its write steps without a person. The tag is the assistant\'s guess, not a check. Read a tile before you pick it.",
    ),
    "modeUnknownDetail": MessageLookupByLibrary.simpleMessage(
      "The agent\'s settings could not be read, so who approves is not known.",
    ),
    "modeWasm": MessageLookupByLibrary.simpleMessage("WASM"),
    "modeWasmNote": MessageLookupByLibrary.simpleMessage(
      "Inside the broker, in the sandbox: no files, only the network it is allowed, memory and time limits. Set by the package kind.",
    ),
    "modeWrite": MessageLookupByLibrary.simpleMessage("Every step"),
    "modeWriteDetail": MessageLookupByLibrary.simpleMessage(
      "A person approves each set and invoke. Recommended.",
    ),
    "modelReviewed": MessageLookupByLibrary.simpleMessage(
      "what the assistant read about it",
    ),
    "modelSays": MessageLookupByLibrary.simpleMessage("the assistant says"),
    "monthsShort": MessageLookupByLibrary.simpleMessage(
      "Jan,Feb,Mar,Apr,May,Jun,Jul,Aug,Sep,Oct,Nov,Dec",
    ),
    "more": MessageLookupByLibrary.simpleMessage("More"),
    "moreButton": m294,
    "moreBytes": m295,
    "moreLines": m296,
    "moreNone": MessageLookupByLibrary.simpleMessage(
      "Tick the nodes the plan is for.",
    ),
    "moreNote": MessageLookupByLibrary.simpleMessage(
      "The rows are the assistant\'s. Its plan for them waits for your approval.",
    ),
    "myAccessAll": MessageLookupByLibrary.simpleMessage("all at"),
    "myAccessGrants": MessageLookupByLibrary.simpleMessage("Grants"),
    "myAccessGrantsNote": MessageLookupByLibrary.simpleMessage(
      "In order: the first grant that matches a key decides its level.",
    ),
    "myAccessHidden": MessageLookupByLibrary.simpleMessage("Not in the rail"),
    "myAccessHiddenNote": MessageLookupByLibrary.simpleMessage(
      "These workspaces need rights your roles do not give. Ask an administrator for a role that has them.",
    ),
    "myAccessMax": MessageLookupByLibrary.simpleMessage("Highest level"),
    "myAccessNeeds": m297,
    "myAccessNoRole": MessageLookupByLibrary.simpleMessage("No role"),
    "myAccessReach": MessageLookupByLibrary.simpleMessage("Sections"),
    "myAccessReachNote": MessageLookupByLibrary.simpleMessage(
      "The gateway checks every request against these. A downstream site is checked as this one.",
    ),
    "myAccessRoles": MessageLookupByLibrary.simpleMessage("Roles"),
    "myAccessRolesNote": MessageLookupByLibrary.simpleMessage(
      "An administrator gives roles in Access › Users.",
    ),
    "myAccessSome": MessageLookupByLibrary.simpleMessage("some at"),
    "myAccessSubtitle": m298,
    "myAccessTitle": MessageLookupByLibrary.simpleMessage("My access"),
    "myBlocksEmpty": MessageLookupByLibrary.simpleMessage(
      "No custom blocks yet. Select blocks on the canvas and choose Create custom block… in their menu.",
    ),
    "myBlocksLibrary": MessageLookupByLibrary.simpleMessage("Site library"),
    "myBlocksOff": MessageLookupByLibrary.simpleMessage(
      "This broker has no custom blocks: its flow engine is older than ADR 0040.",
    ),
    "myBlocksReason": MessageLookupByLibrary.simpleMessage(
      "Needs own blocks in the engine",
    ),
    "myBlocksThisFlow": MessageLookupByLibrary.simpleMessage("This flow"),
    "nSelected": m299,
    "nameIt": MessageLookupByLibrary.simpleMessage("Give the link a name."),
    "nameRule": MessageLookupByLibrary.simpleMessage(
      "Letters, digits, . _ - · not used by another link, a removed link or a site",
    ),
    "nameTaken": MessageLookupByLibrary.simpleMessage(
      "Another link has this name.",
    ),
    "needsConfigOnSys": MessageLookupByLibrary.simpleMessage(
      "Needs config on sys",
    ),
    "needsLevelOn": m300,
    "needsLevelYouHave": m301,
    "needsLevelYouHaveIt": m302,
    "networkError": MessageLookupByLibrary.simpleMessage("Connection problem"),
    "newCertificate": MessageLookupByLibrary.simpleMessage("new certificate"),
    "newDataflow": MessageLookupByLibrary.simpleMessage("New dataflow"),
    "newTask": MessageLookupByLibrary.simpleMessage("New task"),
    "newValue": MessageLookupByLibrary.simpleMessage("New value"),
    "no": MessageLookupByLibrary.simpleMessage("no"),
    "noActionReason": m303,
    "noAgent": MessageLookupByLibrary.simpleMessage(
      "No assistant on this site. The assistant is the agent link: add it, give it an API key, then ask here.",
    ),
    "noAudit": MessageLookupByLibrary.simpleMessage(
      "No audit records you may read.",
    ),
    "noAuditHere": MessageLookupByLibrary.simpleMessage(
      "No records for this node in the last 500 of sys/audit.",
    ),
    "noChildren": MessageLookupByLibrary.simpleMessage(
      "Nothing under this node.",
    ),
    "noEditReason": MessageLookupByLibrary.simpleMessage(
      "This point has no edit action.",
    ),
    "noFlows": MessageLookupByLibrary.simpleMessage(
      "No flows on this site yet.",
    ),
    "noGrants": MessageLookupByLibrary.simpleMessage("No grants you may read."),
    "noHistory": MessageLookupByLibrary.simpleMessage(
      "No recorded values in this range. A watch in sys/history records a point.",
    ),
    "noHistoryAction": MessageLookupByLibrary.simpleMessage(
      "Recording a point is set up in History (watch groups).",
    ),
    "noLocalLinks": MessageLookupByLibrary.simpleMessage(
      "No links run on this broker yet. Add a link to connect a device.",
    ),
    "noParamReason": m304,
    "noPingReason": MessageLookupByLibrary.simpleMessage(
      "This node has no ping action: the driver pings by itself (cfg ping).",
    ),
    "noPoints": MessageLookupByLibrary.simpleMessage(
      "No values here. Open a branch in the tree.",
    ),
    "noPointsYet": MessageLookupByLibrary.simpleMessage("No points yet"),
    "noProfileReason": MessageLookupByLibrary.simpleMessage(
      "The broker has no action to apply a profile to a device yet.",
    ),
    "noReadFlow": MessageLookupByLibrary.simpleMessage(
      "Opening the editor needs read on this flow.",
    ),
    "noRecordedAsk": MessageLookupByLibrary.simpleMessage(
      "To record a value, ask an administrator to add it to a watch group on the History screen.",
    ),
    "noRecordedHow": MessageLookupByLibrary.simpleMessage(
      "To record a value, add it to a watch group on the History screen.",
    ),
    "noRecordedPoints": MessageLookupByLibrary.simpleMessage(
      "The historian records no value of this node.",
    ),
    "noRemoteLinks": MessageLookupByLibrary.simpleMessage(
      "No device connects as an external link.",
    ),
    "noRevisions": MessageLookupByLibrary.simpleMessage("No revisions."),
    "noRoleAsk": MessageLookupByLibrary.simpleMessage("Ask for access"),
    "noRoleAskAgain": MessageLookupByLibrary.simpleMessage("Ask again"),
    "noRoleAsked": MessageLookupByLibrary.simpleMessage("✓ Asked"),
    "noRoleAskedAt": m305,
    "noRoleAskedNext": m306,
    "noRoleDeclined": MessageLookupByLibrary.simpleMessage("Declined"),
    "noRoleDeclinedBy": m307,
    "noRoleDeclinedText": m308,
    "noRoleDeclinedTitle": MessageLookupByLibrary.simpleMessage(
      "Your request was declined",
    ),
    "noRoleGroups": m309,
    "noRoleLostText": m310,
    "noRoleLostTitle": MessageLookupByLibrary.simpleMessage(
      "Studio cannot read the answer now",
    ),
    "noRoleOldText": m311,
    "noRoleOldTitle": m312,
    "noRoleSignedInLocal": MessageLookupByLibrary.simpleMessage(
      "a local account",
    ),
    "noRoleSignedInWith": m313,
    "noRoleText": m314,
    "noRoleTextLocal": m315,
    "noRoleTitle": m316,
    "noRoleWaitingText": m317,
    "noRoleWaitingTitle": MessageLookupByLibrary.simpleMessage(
      "Waiting for an administrator",
    ),
    "noRoleWhy": MessageLookupByLibrary.simpleMessage(
      "Why you need it (shown to the administrators)",
    ),
    "noTasks": MessageLookupByLibrary.simpleMessage(
      "Ask for a change. The agent reads the tree, writes a plan and waits for your approval. Nothing changes until you approve.",
    ),
    "noUpstream": m318,
    "noUsers": MessageLookupByLibrary.simpleMessage("No users you may see."),
    "noValue": MessageLookupByLibrary.simpleMessage("no value"),
    "noWatchGroups": MessageLookupByLibrary.simpleMessage(
      "No watch groups yet. Add one to record points.",
    ),
    "noWatchPaths": MessageLookupByLibrary.simpleMessage(
      "No points in this group.",
    ),
    "none": MessageLookupByLibrary.simpleMessage("none"),
    "noneAsked": MessageLookupByLibrary.simpleMessage("none asked"),
    "notApplied": MessageLookupByLibrary.simpleMessage("not applied"),
    "notBound": MessageLookupByLibrary.simpleMessage("not bound"),
    "notDeployed": MessageLookupByLibrary.simpleMessage("not deployed"),
    "notInstalled": MessageLookupByLibrary.simpleMessage(
      "The broker did not install it.",
    ),
    "notRecorded": MessageLookupByLibrary.simpleMessage("not recorded"),
    "notWritable": MessageLookupByLibrary.simpleMessage(
      "Read only: the driver does not take a value here.",
    ),
    "noteAction": MessageLookupByLibrary.simpleMessage(
      "Dragged from the tree. Runs when run when turns true.",
    ),
    "noteActionBlock": MessageLookupByLibrary.simpleMessage(
      "An action of the tree. It runs on its trigger, on a changed argument, on a period, or by Run.",
    ),
    "noteBlockInputs": MessageLookupByLibrary.simpleMessage(
      "What the block takes. Drag from an input to every inner field it feeds; type its default here. + adds an input.",
    ),
    "noteBlockOutputs": MessageLookupByLibrary.simpleMessage(
      "What the block gives. Drag an inner output onto each. + adds an output.",
    ),
    "noteKnownAs": m319,
    "noteNew": MessageLookupByLibrary.simpleMessage(
      "its own CA · check the code before you trust it",
    ),
    "notePinned": m320,
    "notePlain": MessageLookupByLibrary.simpleMessage(
      "plain http on this computer",
    ),
    "noteTreeNode": MessageLookupByLibrary.simpleMessage(
      "A point of the tree. A read-only point has no input; binding into a writable one writes ~set.",
    ),
    "noteTrusted": MessageLookupByLibrary.simpleMessage(
      "certificate trusted by this computer",
    ),
    "noteWyrmd": m321,
    "nothingInQuarantine": MessageLookupByLibrary.simpleMessage(
      "Nothing waits in quarantine.",
    ),
    "nothingStaged": MessageLookupByLibrary.simpleMessage(
      "Nothing staged. Edit a value or a parameter to stage it.",
    ),
    "nothingToDeploy": MessageLookupByLibrary.simpleMessage(
      "Nothing to deploy",
    ),
    "now": MessageLookupByLibrary.simpleMessage("now"),
    "officialList": MessageLookupByLibrary.simpleMessage("Official list"),
    "officialListNote": MessageLookupByLibrary.simpleMessage(
      "Drivers built into wyrmd and packages from your repository. Pick one, choose where it runs, install.",
    ),
    "officialMark": MessageLookupByLibrary.simpleMessage("official"),
    "offline": MessageLookupByLibrary.simpleMessage(
      "The gateway connection is lost. Reconnecting; values on screen are the last ones received.",
    ),
    "ok": MessageLookupByLibrary.simpleMessage("OK"),
    "onOtherDevices": MessageLookupByLibrary.simpleMessage("On other devices"),
    "onThisBroker": MessageLookupByLibrary.simpleMessage("On this broker"),
    "onWhichBroker": MessageLookupByLibrary.simpleMessage("On which broker"),
    "openFull": MessageLookupByLibrary.simpleMessage("Open full"),
    "openHistoryOf": m322,
    "openInExplorer": MessageLookupByLibrary.simpleMessage("Open in Explorer"),
    "openInLinks": MessageLookupByLibrary.simpleMessage("Open in Links"),
    "openInLinksNote": MessageLookupByLibrary.simpleMessage(
      "Grants, deauthorize and remove are in Links › On other devices.",
    ),
    "openInside": MessageLookupByLibrary.simpleMessage("Open inside"),
    "openItsTree": MessageLookupByLibrary.simpleMessage("Open its tree"),
    "openItsTreeNote": m323,
    "openNodeInExplorer": m324,
    "openRepeatRow": MessageLookupByLibrary.simpleMessage("Open a row"),
    "openReplacement": m325,
    "openSettings": MessageLookupByLibrary.simpleMessage("Open settings"),
    "openingTree": MessageLookupByLibrary.simpleMessage("Opening the tree"),
    "openingTreeOf": m326,
    "operateRunsNow": MessageLookupByLibrary.simpleMessage(
      "Operate · runs now",
    ),
    "operateRunsNowNote": MessageLookupByLibrary.simpleMessage(
      "Runs on the device with your rights and is written to the audit.",
    ),
    "osAndroid": MessageLookupByLibrary.simpleMessage("Android"),
    "osIos": MessageLookupByLibrary.simpleMessage("iOS"),
    "osLinux": MessageLookupByLibrary.simpleMessage("Linux"),
    "osMac": MessageLookupByLibrary.simpleMessage("macOS"),
    "osUnknown": MessageLookupByLibrary.simpleMessage("unknown"),
    "osWeb": MessageLookupByLibrary.simpleMessage("web"),
    "osWindows": MessageLookupByLibrary.simpleMessage("Windows"),
    "outputAccessOn": m327,
    "outputAddUpstreamNote": MessageLookupByLibrary.simpleMessage(
      "One more place this link sends to.",
    ),
    "outputCommandsNeedWrite": MessageLookupByLibrary.simpleMessage(
      "Commands from Home Assistant also need Write on the points they may set.",
    ),
    "outputEyebrow": MessageLookupByLibrary.simpleMessage("Output"),
    "outputGrantNote": MessageLookupByLibrary.simpleMessage(
      "The nodes whose values it may read. It reads nothing without a grant.",
    ),
    "outputNoAccess": MessageLookupByLibrary.simpleMessage("none"),
    "outputNoAnswer": MessageLookupByLibrary.simpleMessage(
      "Done. The link said nothing more.",
    ),
    "outputNoUpstreams": MessageLookupByLibrary.simpleMessage(
      "No upstream yet. Add one to start sending.",
    ),
    "outputNote": MessageLookupByLibrary.simpleMessage(
      "Its settings and counters are in its own tree.",
    ),
    "outputNothingSent": MessageLookupByLibrary.simpleMessage(
      "nothing sent yet",
    ),
    "outputReadsNothing": MessageLookupByLibrary.simpleMessage(
      "This link reads nothing yet. Grant it Read on the nodes whose values go up.",
    ),
    "outputRunConfirm": m328,
    "outputSentAt": m329,
    "outputUpstreams": MessageLookupByLibrary.simpleMessage("Upstreams"),
    "outputUpstreamsCount": m330,
    "outputWaiting": m331,
    "package": MessageLookupByLibrary.simpleMessage("package"),
    "packageNamed": m332,
    "packageSummary": MessageLookupByLibrary.simpleMessage(
      "Package from your repository · SHA-256 checked against the index on download",
    ),
    "packageUrl": MessageLookupByLibrary.simpleMessage("Package URL (HTTPS)"),
    "pairsCount": m333,
    "paletteBlocks": MessageLookupByLibrary.simpleMessage("Blocks"),
    "paletteMyBlocks": MessageLookupByLibrary.simpleMessage("My blocks"),
    "paletteTree": MessageLookupByLibrary.simpleMessage("Tree"),
    "panelCanvas": MessageLookupByLibrary.simpleMessage("editor canvas"),
    "panelDrawer": MessageLookupByLibrary.simpleMessage("drawer"),
    "panelInspector": MessageLookupByLibrary.simpleMessage("inspector"),
    "panelMayDo": MessageLookupByLibrary.simpleMessage("What it may do"),
    "panelThisTask": MessageLookupByLibrary.simpleMessage("This task"),
    "panelTree": MessageLookupByLibrary.simpleMessage("tree"),
    "panelWorkspace": MessageLookupByLibrary.simpleMessage("workspace"),
    "paramClear": MessageLookupByLibrary.simpleMessage("Clear"),
    "paramCleared": MessageLookupByLibrary.simpleMessage(
      "Cleared: the stored value is taken away",
    ),
    "paramCount": m334,
    "paramUndoClear": MessageLookupByLibrary.simpleMessage("Undo"),
    "paramsJson": m335,
    "paramsNotJson": m336,
    "paramsNotObject": MessageLookupByLibrary.simpleMessage(
      "The parameters must be one JSON object.",
    ),
    "paramsNote": MessageLookupByLibrary.simpleMessage(
      "The node\'s ~meta as the broker declares it: its profile, cfg and attr.",
    ),
    "paramsStaged": MessageLookupByLibrary.simpleMessage(
      "A change of the agent\'s params is staged. It runs when you apply it in Review.",
    ),
    "passed": MessageLookupByLibrary.simpleMessage("passed"),
    "password": MessageLookupByLibrary.simpleMessage("Password"),
    "passwordBlank": MessageLookupByLibrary.simpleMessage(
      "A password cannot be empty or only spaces.",
    ),
    "pickKeyFull": m337,
    "pickKeyHint": m338,
    "pickKeyOutside": m339,
    "pickKeySelected": MessageLookupByLibrary.simpleMessage(
      "selected in Explorer",
    ),
    "pickKeyTyped": m340,
    "pickOne": MessageLookupByLibrary.simpleMessage(
      "Pick a link from the list.",
    ),
    "pickPointHint": MessageLookupByLibrary.simpleMessage(
      "Click a point to see its trend; ⌘/Ctrl-click adds up to three.",
    ),
    "pickPointTrend": MessageLookupByLibrary.simpleMessage(
      "Pick a point to see its trend",
    ),
    "pickedFrom": m341,
    "pickedWithStandby": m342,
    "pinField": MessageLookupByLibrary.simpleMessage("Pin to block"),
    "pinLocked": MessageLookupByLibrary.simpleMessage(
      "A bound field stays on the block",
    ),
    "ping": MessageLookupByLibrary.simpleMessage("Ping"),
    "pipelineOpenCopy": MessageLookupByLibrary.simpleMessage(
      "Open the block as this copy runs it",
    ),
    "pipelineOpenRow": MessageLookupByLibrary.simpleMessage(
      "Open the block as this row runs it",
    ),
    "planCard": MessageLookupByLibrary.simpleMessage("Plan"),
    "planChecked": MessageLookupByLibrary.simpleMessage(
      "awaiting approval · checked",
    ),
    "planCheckedPartly": m343,
    "planNeedsStep": m344,
    "planNote": MessageLookupByLibrary.simpleMessage(
      "The plan is in the task\'s record. Studio shows it when the gateway can read documents (docs/studio.md §10 item 11). Read it with wyrm-agent for now.",
    ),
    "planSaved": m345,
    "planSavedSecrets": m346,
    "planSavedStep": m347,
    "planSecretNote": MessageLookupByLibrary.simpleMessage(
      "A secret argument is not shown. The approval is still for the value the plan holds.",
    ),
    "planSleep": m348,
    "planSteps": m349,
    "planTimeout": m350,
    "planWaiting": MessageLookupByLibrary.simpleMessage(
      "The plan waits for approval. Nothing runs before it.",
    ),
    "planWhyNote": MessageLookupByLibrary.simpleMessage(
      "The lines after “why” and under “the assistant says” come from the model; a warning on the yellow band is the link\'s own check. Read the key and the arguments of each step: they are what runs.",
    ),
    "pleaseCheckYourNetworkSettings": MessageLookupByLibrary.simpleMessage(
      "Please check your network settings.",
    ),
    "pleaseLogInAgain": MessageLookupByLibrary.simpleMessage(
      "Please log in again.",
    ),
    "pointR": MessageLookupByLibrary.simpleMessage("R"),
    "pointRw": MessageLookupByLibrary.simpleMessage("RW"),
    "pointsCount": m351,
    "pointsNote": MessageLookupByLibrary.simpleMessage(
      "Values update live. Edits are staged in this session; nothing is written to the device until you apply.",
    ),
    "portBad": MessageLookupByLibrary.simpleMessage("The port is 1 to 65535."),
    "portsCount": m352,
    "prefixesLabel": MessageLookupByLibrary.simpleMessage(
      "Where it may propose changes",
    ),
    "prefixesNote": MessageLookupByLibrary.simpleMessage(
      "allowed_prefixes · outside them a step is refused at the check.",
    ),
    "preloadBlocks": MessageLookupByLibrary.simpleMessage(
      "Reading the flow blocks",
    ),
    "preloadFlows": MessageLookupByLibrary.simpleMessage("Reading the flows"),
    "preloadLater": m353,
    "preloadLinks": MessageLookupByLibrary.simpleMessage("Reading the links"),
    "preloadSites": MessageLookupByLibrary.simpleMessage("Reading the sites"),
    "preloadTree": m354,
    "previewGone": MessageLookupByLibrary.simpleMessage(
      "This project cannot be shown here: open it again from Studio\'s icon in the tray once you are logged in.",
    ),
    "previewInvalid": m355,
    "previewKeepInFocus": MessageLookupByLibrary.simpleMessage("Keep in focus"),
    "previewTag": MessageLookupByLibrary.simpleMessage("preview"),
    "probeButton": MessageLookupByLibrary.simpleMessage("Probe"),
    "probeNote": MessageLookupByLibrary.simpleMessage(
      "One HTTPS request per address to /api/info, 16 at a time, at most 1024 addresses. Ask before probing a network that is not yours.",
    ),
    "probePortField": MessageLookupByLibrary.simpleMessage("Port"),
    "probeRangeField": MessageLookupByLibrary.simpleMessage("Range"),
    "probeRangeTitle": MessageLookupByLibrary.simpleMessage(
      "Probe a range instead",
    ),
    "problemCodeMismatch": MessageLookupByLibrary.simpleMessage(
      "Not offered: the CA code it announced is not the code of its CA.",
    ),
    "problemInvalid": MessageLookupByLibrary.simpleMessage("invalid"),
    "problemNoAnswer": m356,
    "problemNoCa": MessageLookupByLibrary.simpleMessage(
      "Not offered: this computer does not trust its certificate, and it sends no CA to check.",
    ),
    "problemNoInfo": MessageLookupByLibrary.simpleMessage(
      "Not offered: this wyrmd is older than Studio needs (no /api/info).",
    ),
    "problemNoName": MessageLookupByLibrary.simpleMessage(
      "Not offered: its certificate names neither this address nor a host name. Type its address.",
    ),
    "problemPlainHttp": MessageLookupByLibrary.simpleMessage(
      "Not offered: plain http off this computer is refused (insecure_plaintext).",
    ),
    "problemStudioTooOld": m357,
    "problemUnnamed": MessageLookupByLibrary.simpleMessage("name the flow"),
    "problems": MessageLookupByLibrary.simpleMessage("Problems"),
    "problemsClear": MessageLookupByLibrary.simpleMessage("Clear all"),
    "problemsClose": MessageLookupByLibrary.simpleMessage("Close problems"),
    "problemsCount": m358,
    "problemsEmpty": MessageLookupByLibrary.simpleMessage(
      "No problems in this session.",
    ),
    "problemsNote": MessageLookupByLibrary.simpleMessage(
      "Failures of things Studio did on its own (reads, refreshes, live values) and every dialog you closed. Kept until Studio quits; newest first.",
    ),
    "problemsShown": MessageLookupByLibrary.simpleMessage("shown as a dialog"),
    "problemsTitle": MessageLookupByLibrary.simpleMessage(
      "Problems · this session",
    ),
    "purgeHistory": MessageLookupByLibrary.simpleMessage("Purge a time range"),
    "purgeHistoryNote": MessageLookupByLibrary.simpleMessage(
      "Deletes the recorded rows of a range, for every point.",
    ),
    "qCheckFailed": MessageLookupByLibrary.simpleMessage(
      "The package did not pass",
    ),
    "qCheckOk": MessageLookupByLibrary.simpleMessage("The package looks right"),
    "qChoose": MessageLookupByLibrary.simpleMessage("What do you want to add?"),
    "qFailed": MessageLookupByLibrary.simpleMessage(
      "The broker did not install it",
    ),
    "qInstalled": m359,
    "qInstalling": m360,
    "qRun": MessageLookupByLibrary.simpleMessage(
      "Where should it run, and under what name?",
    ),
    "qualityBad": MessageLookupByLibrary.simpleMessage("bad"),
    "qualityGood": MessageLookupByLibrary.simpleMessage("good"),
    "qualityUncertain": MessageLookupByLibrary.simpleMessage("uncertain"),
    "quarantine": MessageLookupByLibrary.simpleMessage("Quarantine"),
    "quarantineAndAdmission": MessageLookupByLibrary.simpleMessage(
      "Quarantine and admission",
    ),
    "quarantineAndAdmissionNote": MessageLookupByLibrary.simpleMessage(
      "Unknown certificates wait in Links › Quarantine.",
    ),
    "rangeBadPart": MessageLookupByLibrary.simpleMessage(
      "Each part of an address is 0 to 255.",
    ),
    "rangeBadPrefix": MessageLookupByLibrary.simpleMessage(
      "The prefix is 0 to 32.",
    ),
    "rangeBadText": MessageLookupByLibrary.simpleMessage(
      "Write an IPv4 range, as 10.0.7.0/24.",
    ),
    "rangeTooBig": MessageLookupByLibrary.simpleMessage(
      "At most 1024 addresses: a /22 or smaller.",
    ),
    "reachesSites": m361,
    "readAgain": MessageLookupByLibrary.simpleMessage("Read again"),
    "readFailed": MessageLookupByLibrary.simpleMessage("read failed"),
    "readFailedTip": m362,
    "readableHistoryCapped": MessageLookupByLibrary.simpleMessage(
      "The search stopped at its limit: open a branch in Explorer to find more.",
    ),
    "readableHistoryEmpty": MessageLookupByLibrary.simpleMessage(
      "No recorded point you may read was found.",
    ),
    "readableHistoryNote": MessageLookupByLibrary.simpleMessage(
      "Points whose values a watch records, in the sections your role reaches. Pick one to open its trend.",
    ),
    "readableHistoryPoints": MessageLookupByLibrary.simpleMessage(
      "Recorded points",
    ),
    "readableHistorySearch": MessageLookupByLibrary.simpleMessage(
      "Search again",
    ),
    "readableHistorySearching": MessageLookupByLibrary.simpleMessage(
      "Searching the tree…",
    ),
    "readableHistorySubtitle": m363,
    "readableHistoryTitle": MessageLookupByLibrary.simpleMessage("History"),
    "readsNote": MessageLookupByLibrary.simpleMessage(
      "Reading needs no approval. What it reads stays inside your rights and its own.",
    ),
    "recordInHistory": MessageLookupByLibrary.simpleMessage(
      "Record in history…",
    ),
    "recorded": MessageLookupByLibrary.simpleMessage("recorded"),
    "recordedPoints": m364,
    "recordedPointsNote": MessageLookupByLibrary.simpleMessage(
      "The values of this node that the historian records. Select one to see its trend and rows.",
    ),
    "refresh": MessageLookupByLibrary.simpleMessage("Refresh"),
    "refusalBadPassword": MessageLookupByLibrary.simpleMessage(
      "the password is wrong",
    ),
    "refusalConfirmRequired": MessageLookupByLibrary.simpleMessage(
      "it asks for a confirmation first",
    ),
    "refusalDeviceRemoved": MessageLookupByLibrary.simpleMessage(
      "this device was removed",
    ),
    "refusalDevicesOff": MessageLookupByLibrary.simpleMessage(
      "unlocking with a device is off on this gateway",
    ),
    "refusalPasswordChanged": MessageLookupByLibrary.simpleMessage(
      "the password changed",
    ),
    "refusalPasswordDue": MessageLookupByLibrary.simpleMessage(
      "the password is due again",
    ),
    "refusalPasswordRequired": MessageLookupByLibrary.simpleMessage(
      "it asks for the password first",
    ),
    "refusalTooManyDevices": MessageLookupByLibrary.simpleMessage(
      "this user has too many devices",
    ),
    "refuseLoop": MessageLookupByLibrary.simpleMessage(
      "This closes a loop (only a delay may)",
    ),
    "refuseNeedsBroker": m365,
    "refuseNoInput": m366,
    "refuseOutput": MessageLookupByLibrary.simpleMessage(
      "Outputs cannot be bound",
    ),
    "refuseSelf": MessageLookupByLibrary.simpleMessage(
      "A block cannot feed itself",
    ),
    "refuseType": m367,
    "reject": MessageLookupByLibrary.simpleMessage("Reject"),
    "rejectNote": MessageLookupByLibrary.simpleMessage(
      "This certificate is refused from now on.",
    ),
    "rejectPlanHint": MessageLookupByLibrary.simpleMessage("Reason"),
    "rejectPlanNote": MessageLookupByLibrary.simpleMessage(
      "The plan is not run. The reason is kept in the task\'s record.",
    ),
    "rejectPlanTitle": MessageLookupByLibrary.simpleMessage("Reject the plan?"),
    "rejectTitle": m368,
    "relayedFooter": MessageLookupByLibrary.simpleMessage(
      "Nothing to do from here: it came in with its relay. Deauthorize the relay to cut it off.",
    ),
    "relaysSites": m369,
    "rememberGatewayAndUser": MessageLookupByLibrary.simpleMessage(
      "Remember the gateway and user on this computer",
    ),
    "remoteFooter": MessageLookupByLibrary.simpleMessage(
      "If the device is lost or stolen: Remove for good. Deauthorize is the pause: approve it again from quarantine and it keeps its name and tree.",
    ),
    "remove": MessageLookupByLibrary.simpleMessage("Remove"),
    "removeBlock": MessageLookupByLibrary.simpleMessage("Remove block"),
    "removeDeletesTree": MessageLookupByLibrary.simpleMessage(
      "It stops, and its tree is deleted. The name can be used again.",
    ),
    "removeEllipsis": MessageLookupByLibrary.simpleMessage("Remove…"),
    "removeGroup": MessageLookupByLibrary.simpleMessage("Remove the group"),
    "removeGroupNote": MessageLookupByLibrary.simpleMessage(
      "It stops recording; its rows stay unless you purge them.",
    ),
    "removeInput": MessageLookupByLibrary.simpleMessage(
      "Remove the last input",
    ),
    "removeLinkTitle": m370,
    "removePair": MessageLookupByLibrary.simpleMessage("Remove the last case"),
    "removePort": MessageLookupByLibrary.simpleMessage("Remove the last port"),
    "removeRetiresId": MessageLookupByLibrary.simpleMessage(
      "It stops, its tree is deleted, and its id is retired: it cannot be used again.",
    ),
    "removeUser": MessageLookupByLibrary.simpleMessage("Remove user"),
    "removeUserNote": MessageLookupByLibrary.simpleMessage(
      "They cannot log in again; their sessions end.",
    ),
    "removeUserTitle": m371,
    "replacedNote": m372,
    "replacedTitle": MessageLookupByLibrary.simpleMessage("replaced"),
    "requiredField": MessageLookupByLibrary.simpleMessage("Required field"),
    "resultNoValue": MessageLookupByLibrary.simpleMessage("—"),
    "resultNote": MessageLookupByLibrary.simpleMessage(
      "The keys the plan touched, with their values now.",
    ),
    "resultOf": m373,
    "resultTitle": MessageLookupByLibrary.simpleMessage("Result"),
    "returns": m374,
    "review": MessageLookupByLibrary.simpleMessage("Review"),
    "reviewAndApply": MessageLookupByLibrary.simpleMessage("Review and apply"),
    "reviewNote": m375,
    "reviewingNote": MessageLookupByLibrary.simpleMessage(
      "The assistant reads why it stopped…",
    ),
    "revision": m376,
    "revisionNow": m377,
    "rightCall": MessageLookupByLibrary.simpleMessage("call"),
    "rightMemory": MessageLookupByLibrary.simpleMessage("memory"),
    "rightMib": m378,
    "rightMs": m379,
    "rightNetwork": MessageLookupByLibrary.simpleMessage("network"),
    "rightOn": m380,
    "rightStore": MessageLookupByLibrary.simpleMessage("store"),
    "rightsChanged": MessageLookupByLibrary.simpleMessage(
      "Your rights changed",
    ),
    "rightsChangedLine": MessageLookupByLibrary.simpleMessage(
      "The rail and the screens now follow your new rights.",
    ),
    "rightsLine": m381,
    "rightsNone": MessageLookupByLibrary.simpleMessage("none"),
    "rightsNote": MessageLookupByLibrary.simpleMessage(
      "Without this the broker installs nothing. Grants change later with Grant access; other values with the link\'s params.",
    ),
    "rightsTitle": MessageLookupByLibrary.simpleMessage(
      "The package asks for these rights",
    ),
    "roleOnSite": m382,
    "rollBack": MessageLookupByLibrary.simpleMessage("Roll back"),
    "rollBackNote": MessageLookupByLibrary.simpleMessage(
      "Its parameters become a new revision and the link restarts with them.",
    ),
    "rollBackTo": m383,
    "rowBarEditsAll": MessageLookupByLibrary.simpleMessage(
      "An edit here changes the block for every row",
    ),
    "rowBarEditsAllCopies": MessageLookupByLibrary.simpleMessage(
      "An edit here changes the block for every copy",
    ),
    "rowBarNext": MessageLookupByLibrary.simpleMessage("Next row"),
    "rowBarNextCopy": MessageLookupByLibrary.simpleMessage("Next copy"),
    "rowBarNumber": MessageLookupByLibrary.simpleMessage(
      "Row number, from 0: press Enter to show it",
    ),
    "rowBarNumberCopy": MessageLookupByLibrary.simpleMessage(
      "Copy number, from 0: press Enter to show it",
    ),
    "rowBarOf": m384,
    "rowBarPrevious": MessageLookupByLibrary.simpleMessage("Previous row"),
    "rowBarPreviousCopy": MessageLookupByLibrary.simpleMessage("Previous copy"),
    "rowBarRunning": MessageLookupByLibrary.simpleMessage("Running"),
    "rowBarStopped": MessageLookupByLibrary.simpleMessage(
      "No instance runs at this row",
    ),
    "rowBarStoppedCopy": MessageLookupByLibrary.simpleMessage(
      "The list has no copy with this number",
    ),
    "rowBarUnseen": MessageLookupByLibrary.simpleMessage(
      "This broker does not show the values of one row",
    ),
    "rowBarWaiting": MessageLookupByLibrary.simpleMessage(
      "Waiting for live values",
    ),
    "rowsAdd": MessageLookupByLibrary.simpleMessage("Add a row"),
    "rowsAddField": MessageLookupByLibrary.simpleMessage("Add field"),
    "rowsAddItem": MessageLookupByLibrary.simpleMessage("Add item"),
    "rowsAnswered": m385,
    "rowsEmpty": MessageLookupByLibrary.simpleMessage("No rows yet"),
    "rowsEmptyList": MessageLookupByLibrary.simpleMessage("No items"),
    "rowsEmptyMap": MessageLookupByLibrary.simpleMessage("No fields"),
    "rowsKey": MessageLookupByLibrary.simpleMessage("Key"),
    "rowsKeyMissing": MessageLookupByLibrary.simpleMessage(
      "Name this field: a field needs a key",
    ),
    "rowsKeyTwice": m386,
    "rowsKindFlag": MessageLookupByLibrary.simpleMessage("true/false"),
    "rowsKindList": MessageLookupByLibrary.simpleMessage("list"),
    "rowsKindMap": MessageLookupByLibrary.simpleMessage("map"),
    "rowsKindNone": MessageLookupByLibrary.simpleMessage("null"),
    "rowsKindNumber": MessageLookupByLibrary.simpleMessage("number"),
    "rowsKindText": MessageLookupByLibrary.simpleMessage("text"),
    "rowsRemove": MessageLookupByLibrary.simpleMessage("Remove"),
    "rowsRequiredMark": MessageLookupByLibrary.simpleMessage(" *"),
    "rowsTooDeep": MessageLookupByLibrary.simpleMessage(
      "Nested too deep to edit here; kept as it is",
    ),
    "rstAcceptLinks": MessageLookupByLibrary.simpleMessage(
      "Accept the rights and network the links of the file ask for",
    ),
    "rstAcceptPackages": MessageLookupByLibrary.simpleMessage(
      "Accept the rights and network the packages of the file ask for",
    ),
    "rstAdd": MessageLookupByLibrary.simpleMessage(
      "Add only: links and storage nodes that do not exist yet; nothing replaced, no restart",
    ),
    "rstAddNote": MessageLookupByLibrary.simpleMessage("Nothing is replaced"),
    "rstAdded": MessageLookupByLibrary.simpleMessage(
      "Added; nothing was replaced, no restart",
    ),
    "rstApplied": MessageLookupByLibrary.simpleMessage(
      "The backup was applied; the broker runs on it",
    ),
    "rstCheck": MessageLookupByLibrary.simpleMessage("Check the file"),
    "rstChecked": MessageLookupByLibrary.simpleMessage("Checked"),
    "rstChoose": MessageLookupByLibrary.simpleMessage("Choose the file…"),
    "rstConfigNever": MessageLookupByLibrary.simpleMessage(
      "A copy for reference; a restore never writes it.",
    ),
    "rstConfirmKeys": MessageLookupByLibrary.simpleMessage(
      "Tick Replace the site\'s keys first",
    ),
    "rstControlOther": MessageLookupByLibrary.simpleMessage(
      "The control plane does not open with this broker\'s keys",
    ),
    "rstControlOtherNote": MessageLookupByLibrary.simpleMessage(
      "It is restored only together with Keys and secrets.",
    ),
    "rstDoAdd": MessageLookupByLibrary.simpleMessage("Add"),
    "rstDoReplace": MessageLookupByLibrary.simpleMessage("Restore and restart"),
    "rstFactSections": MessageLookupByLibrary.simpleMessage("Sections"),
    "rstFile": m387,
    "rstFileNote": m388,
    "rstHow": MessageLookupByLibrary.simpleMessage("How"),
    "rstInTheFile": MessageLookupByLibrary.simpleMessage("In the file"),
    "rstKeysDiffer": MessageLookupByLibrary.simpleMessage(
      "This site\'s CA, other key files",
    ),
    "rstKeysNeedPassphrase": MessageLookupByLibrary.simpleMessage(
      "Give the passphrase of the backup: the keys are restored only with it.",
    ),
    "rstKeysNone": MessageLookupByLibrary.simpleMessage("No keys in the file"),
    "rstKeysNoneNote": MessageLookupByLibrary.simpleMessage(
      "This broker keeps its own keys.",
    ),
    "rstKeysOther": MessageLookupByLibrary.simpleMessage("Another CA"),
    "rstKeysOtherNote": MessageLookupByLibrary.simpleMessage(
      "Restoring the keys changes the site\'s identity: links, operators and peer brokers enrol again.",
    ),
    "rstKeysSame": MessageLookupByLibrary.simpleMessage("The same keys"),
    "rstKeysSameNote": MessageLookupByLibrary.simpleMessage(
      "Every key file of the backup is this broker\'s; tokens and certificates stay valid.",
    ),
    "rstLinkExists": MessageLookupByLibrary.simpleMessage("exists here"),
    "rstLinkNew": MessageLookupByLibrary.simpleMessage("new"),
    "rstLinks": m389,
    "rstLogIn": MessageLookupByLibrary.simpleMessage("Log in again"),
    "rstLost": MessageLookupByLibrary.simpleMessage(
      "The broker did not come back for this session",
    ),
    "rstLostNote": MessageLookupByLibrary.simpleMessage(
      "It may still be starting, or it runs with other keys: after a restore of Keys and secrets this session is no longer the site\'s. Log in again; if the gateway does not answer, look at the broker on its host.",
    ),
    "rstNotApplied": MessageLookupByLibrary.simpleMessage(
      "The restore was not applied",
    ),
    "rstNotAppliedNote": MessageLookupByLibrary.simpleMessage(
      "The broker put everything back and runs on the state it had. The plan and the reason are kept on the host in data_dir/restore.failed.",
    ),
    "rstNotChecked": MessageLookupByLibrary.simpleMessage(
      "Upload and check the file first",
    ),
    "rstNotInAdd": MessageLookupByLibrary.simpleMessage(
      "Add takes links and storage only.",
    ),
    "rstNothingTicked": MessageLookupByLibrary.simpleMessage(
      "Tick a section this mode takes",
    ),
    "rstOtherSite": m390,
    "rstOtherSiteNote": MessageLookupByLibrary.simpleMessage(
      "The broker refuses a backup of another site name. Set site in wyrmd.json5 to the backup\'s first.",
    ),
    "rstPassphrase": MessageLookupByLibrary.simpleMessage(
      "Passphrase of the backup",
    ),
    "rstPassphraseKept": MessageLookupByLibrary.simpleMessage(
      "Sent again with the restore. Studio never stores it.",
    ),
    "rstPassphraseNote": MessageLookupByLibrary.simpleMessage(
      "Only for a backup sealed with one. Studio never stores it.",
    ),
    "rstPick": MessageLookupByLibrary.simpleMessage(
      "Pick a .wyrm-backup file.",
    ),
    "rstPickNote": MessageLookupByLibrary.simpleMessage(
      "The file goes to the broker in parts. Nothing changes until you have seen what the broker found in it.",
    ),
    "rstReplace": MessageLookupByLibrary.simpleMessage(
      "Replace what is ticked and restart the broker once (a backup of what it replaces is made first)",
    ),
    "rstReplaceKeys": m391,
    "rstReplaceKeysOther": MessageLookupByLibrary.simpleMessage(
      "Replace the site\'s keys with another CA: links, operators and peer brokers enrol again",
    ),
    "rstReplaceNote": MessageLookupByLibrary.simpleMessage(
      "A backup of what it replaces is made first",
    ),
    "rstReplaceProblems": MessageLookupByLibrary.simpleMessage(
      "The check found problems that block a replace.",
    ),
    "rstReplaceUpstream": MessageLookupByLibrary.simpleMessage(
      "This session reaches the site through an upstream broker: the broker refuses a replace from above. Add is open.",
    ),
    "rstRestarting": m392,
    "rstRestartingMore": MessageLookupByLibrary.simpleMessage(
      "A backup of what is replaced was made first (pre-restore, in Backups). The broker stops, and its next start applies the staged sections before any store opens.",
    ),
    "rstRestartingNote": MessageLookupByLibrary.simpleMessage(
      "Studio reconnects by itself.",
    ),
    "rstSchemas": MessageLookupByLibrary.simpleMessage(
      "Store formats differ (backup → here)",
    ),
    "rstStillUploading": MessageLookupByLibrary.simpleMessage(
      "The file is still going to the broker",
    ),
    "rstTick": MessageLookupByLibrary.simpleMessage("tick what to bring back"),
    "rstTitle": m393,
    "rstUnknown": MessageLookupByLibrary.simpleMessage("The broker is back"),
    "rstUnknownNote": MessageLookupByLibrary.simpleMessage(
      "Its audit shows neither restore_applied nor restore_failed yet. Look at System › Log before you rely on the restore.",
    ),
    "rstUploaded": MessageLookupByLibrary.simpleMessage(
      "The file is on the broker",
    ),
    "rstUploadedNote": MessageLookupByLibrary.simpleMessage(
      "Nothing was changed yet. The check reads its manifest and compares it with this broker.",
    ),
    "rstUploading": m394,
    "rstUploadingButton": MessageLookupByLibrary.simpleMessage("Uploading…"),
    "runBlock": MessageLookupByLibrary.simpleMessage("Run"),
    "runDraft": MessageLookupByLibrary.simpleMessage(
      "Deploy first: Run acts on the deployed version, and the draft differs from it",
    ),
    "runNoBroker": MessageLookupByLibrary.simpleMessage(
      "This broker has no trigger action (its flow engine is older than ADR 0040)",
    ),
    "runNoInstance": MessageLookupByLibrary.simpleMessage(
      "Open the block from an instance to run it",
    ),
    "runNotDeployed": MessageLookupByLibrary.simpleMessage(
      "Deploy the flow first",
    ),
    "runNotRun": MessageLookupByLibrary.simpleMessage("not run"),
    "runNow": MessageLookupByLibrary.simpleMessage("Run now"),
    "runNowNote": m395,
    "runOff": MessageLookupByLibrary.simpleMessage("The block is disabled"),
    "runOnStartTitle": MessageLookupByLibrary.simpleMessage(
      "Run on every start?",
    ),
    "runPassed": MessageLookupByLibrary.simpleMessage("all steps passed"),
    "runPassedIn": m396,
    "runPassedLeftOut": m397,
    "runRunning": MessageLookupByLibrary.simpleMessage("running…"),
    "runStopped": m398,
    "runStoppedFirst": MessageLookupByLibrary.simpleMessage(
      "stopped · nothing was changed",
    ),
    "runStoppedOne": m399,
    "runStopsNote": MessageLookupByLibrary.simpleMessage(
      "stops at the first step that fails",
    ),
    "runTitle": m400,
    "runTitleEnded": m401,
    "runWaiting": MessageLookupByLibrary.simpleMessage("waiting"),
    "running": MessageLookupByLibrary.simpleMessage("Running"),
    "runningNote": MessageLookupByLibrary.simpleMessage(
      "The agent works on it. Cancel stops it; what was done stays done.",
    ),
    "runsOn": m402,
    "runsOnAnotherDevice": MessageLookupByLibrary.simpleMessage(
      "Runs on another device",
    ),
    "sameCallCli": MessageLookupByLibrary.simpleMessage(
      "Same call from the CLI",
    ),
    "saveAnswerAs": MessageLookupByLibrary.simpleMessage("Save as…"),
    "saveAnswerTitle": m403,
    "saveAsPlan": MessageLookupByLibrary.simpleMessage("Save as a plan"),
    "savePlanTitle": m404,
    "scAddToSelection": MessageLookupByLibrary.simpleMessage(
      "Add to or take from the selection",
    ),
    "scClick": MessageLookupByLibrary.simpleMessage("click"),
    "scCopy": MessageLookupByLibrary.simpleMessage("Copy"),
    "scCut": MessageLookupByLibrary.simpleMessage("Cut"),
    "scDelete": MessageLookupByLibrary.simpleMessage("Delete"),
    "scDeploy": MessageLookupByLibrary.simpleMessage("Deploy (asks first)"),
    "scDoubleClick": MessageLookupByLibrary.simpleMessage("double click"),
    "scDrag": MessageLookupByLibrary.simpleMessage("drag"),
    "scDragEmpty": MessageLookupByLibrary.simpleMessage("drag on empty canvas"),
    "scDragHeader": MessageLookupByLibrary.simpleMessage("drag a header"),
    "scDuplicate": MessageLookupByLibrary.simpleMessage("Duplicate"),
    "scEscape": MessageLookupByLibrary.simpleMessage(
      "Cancel, clear the selection",
    ),
    "scGroupEdit": MessageLookupByLibrary.simpleMessage("Editing"),
    "scGroupSelect": MessageLookupByLibrary.simpleMessage("Selection"),
    "scGroupView": MessageLookupByLibrary.simpleMessage("View and flow"),
    "scHelp": MessageLookupByLibrary.simpleMessage("This card"),
    "scMarquee": MessageLookupByLibrary.simpleMessage("Select with a marquee"),
    "scMiddleDrag": MessageLookupByLibrary.simpleMessage("middle button drag"),
    "scMoveSelection": MessageLookupByLibrary.simpleMessage(
      "Move the selection",
    ),
    "scNote": MessageLookupByLibrary.simpleMessage(
      "Keys work while no text field has the focus.",
    ),
    "scNudge": MessageLookupByLibrary.simpleMessage("Move by one grid step"),
    "scNudgeFar": MessageLookupByLibrary.simpleMessage("10 steps"),
    "scOr": MessageLookupByLibrary.simpleMessage("or"),
    "scPan": MessageLookupByLibrary.simpleMessage("Pan"),
    "scPaste": MessageLookupByLibrary.simpleMessage("Paste"),
    "scPinch": MessageLookupByLibrary.simpleMessage("pinch"),
    "scRedo": MessageLookupByLibrary.simpleMessage("Redo"),
    "scScroll": MessageLookupByLibrary.simpleMessage("wheel / two fingers"),
    "scSearchPalette": MessageLookupByLibrary.simpleMessage("Find a block"),
    "scSelectAll": MessageLookupByLibrary.simpleMessage("Select all"),
    "scSpace": MessageLookupByLibrary.simpleMessage("Space"),
    "scTitle": MessageLookupByLibrary.simpleMessage("Keyboard and mouse"),
    "scUnbind": MessageLookupByLibrary.simpleMessage("Unbind a field"),
    "scUndo": MessageLookupByLibrary.simpleMessage("Undo"),
    "scViewValue": MessageLookupByLibrary.simpleMessage(
      "View the value under the pointer",
    ),
    "scWheel": MessageLookupByLibrary.simpleMessage("wheel"),
    "scZoom": MessageLookupByLibrary.simpleMessage("Zoom"),
    "scZoomFit": MessageLookupByLibrary.simpleMessage("Fit all blocks"),
    "scZoomIn": MessageLookupByLibrary.simpleMessage("Zoom in"),
    "scZoomOut": MessageLookupByLibrary.simpleMessage("Zoom out"),
    "scZoomReset": MessageLookupByLibrary.simpleMessage("Zoom to 100 %"),
    "scopeEdit": MessageLookupByLibrary.simpleMessage("Edit the scope"),
    "scopeEmpty": MessageLookupByLibrary.simpleMessage(
      "Type a scope: a key from a wire needs one",
    ),
    "scopeNote": MessageLookupByLibrary.simpleMessage(
      "A key that comes on the wire is read only inside this scope. Whoever deploys must be able to read all of it.",
    ),
    "scopeOtherSite": MessageLookupByLibrary.simpleMessage(
      "A scope lies in this site",
    ),
    "scopeSection": MessageLookupByLibrary.simpleMessage(
      "A scope starts with downstream, dataflows or storage",
    ),
    "scopeSegment": MessageLookupByLibrary.simpleMessage(
      "Not a key expression: segments of letters, digits, _ . - or * and **",
    ),
    "scopeTitle": MessageLookupByLibrary.simpleMessage(
      "This block may read keys under",
    ),
    "screenOf": m405,
    "searchHint": MessageLookupByLibrary.simpleMessage(
      "Go to a node, action or link",
    ),
    "searchLinks": MessageLookupByLibrary.simpleMessage("Search the list"),
    "secAttributes": MessageLookupByLibrary.simpleMessage("Attributes"),
    "secDiagnostics": MessageLookupByLibrary.simpleMessage("Diagnostics"),
    "secParameters": MessageLookupByLibrary.simpleMessage("Parameters"),
    "secPolling": MessageLookupByLibrary.simpleMessage("Polling"),
    "secPublish": MessageLookupByLibrary.simpleMessage(
      "What the tree will publish",
    ),
    "secRegister": MessageLookupByLibrary.simpleMessage("Register"),
    "secState": MessageLookupByLibrary.simpleMessage("State"),
    "secValue": MessageLookupByLibrary.simpleMessage("Value"),
    "secWrite": MessageLookupByLibrary.simpleMessage("Write"),
    "secretName": MessageLookupByLibrary.simpleMessage("Name"),
    "secretValue": MessageLookupByLibrary.simpleMessage(
      "Value (empty deletes it)",
    ),
    "secretsNote": MessageLookupByLibrary.simpleMessage(
      "A secret is sealed by the broker and never shown again; the link reads it by name.",
    ),
    "sectionEarlier": MessageLookupByLibrary.simpleMessage("Earlier"),
    "sectionNow": MessageLookupByLibrary.simpleMessage("Now"),
    "securityAdded": m406,
    "securityConfirm": MessageLookupByLibrary.simpleMessage(
      "Confirm before config changes",
    ),
    "securityConfirmForced": m407,
    "securityConfirmNone": m408,
    "securityDevicesOn": m409,
    "securityDue": m410,
    "securityForget": MessageLookupByLibrary.simpleMessage("Forget"),
    "securityLockAfter": MessageLookupByLibrary.simpleMessage(
      "Lock Studio after",
    ),
    "securityLockDesc": m411,
    "securityLockOff": MessageLookupByLibrary.simpleMessage("Off"),
    "securityMenu": MessageLookupByLibrary.simpleMessage("Security"),
    "securityMinutes": m412,
    "securityNoBio": MessageLookupByLibrary.simpleMessage(
      "No biometric unlock on this computer: it asks for the password.",
    ),
    "securityNoDevices": MessageLookupByLibrary.simpleMessage(
      "No devices yet.",
    ),
    "securityOn": m413,
    "securityPasswordNeeded": m414,
    "securityPolicy": m415,
    "securityPolicyConfirm": MessageLookupByLibrary.simpleMessage(
      " · confirm config changes",
    ),
    "securityPolicyFresh": MessageLookupByLibrary.simpleMessage(
      "a fresh sign-in from time to time",
    ),
    "securityPolicyOff": MessageLookupByLibrary.simpleMessage("off"),
    "securityPolicyOn": MessageLookupByLibrary.simpleMessage("on"),
    "securityPolicyPassword": m416,
    "securityPolicySignIn": m417,
    "securityPolicySignInNoDays": m418,
    "securityRemove": MessageLookupByLibrary.simpleMessage("Remove"),
    "securityRemoved": MessageLookupByLibrary.simpleMessage(
      "removed · signs in with the password only",
    ),
    "securityRemovedBy": m419,
    "securitySignOutAll": MessageLookupByLibrary.simpleMessage(
      "Sign out everywhere",
    ),
    "securitySignOutAllNote": m420,
    "securitySignedOut": MessageLookupByLibrary.simpleMessage("signed out"),
    "securityThisDevice": MessageLookupByLibrary.simpleMessage("this device"),
    "securityTitle": MessageLookupByLibrary.simpleMessage("Security"),
    "securityTurnOff": MessageLookupByLibrary.simpleMessage("Turn off"),
    "securityTurnOn": MessageLookupByLibrary.simpleMessage("Turn on"),
    "securityUnlockDesc": m421,
    "securityUnlockOffDesc": m422,
    "securityUsedNow": MessageLookupByLibrary.simpleMessage("used now"),
    "seeLinks": MessageLookupByLibrary.simpleMessage("see Links"),
    "seenAgo": m423,
    "seenNow": MessageLookupByLibrary.simpleMessage("now"),
    "selectANode": MessageLookupByLibrary.simpleMessage(
      "Select a node in the tree.",
    ),
    "sessionExpired": MessageLookupByLibrary.simpleMessage("Session expired"),
    "setLogLevel": m424,
    "setLogLevelNote": MessageLookupByLibrary.simpleMessage(
      "Takes effect at once, no restart. Staged with your other edits.",
    ),
    "setPassword": MessageLookupByLibrary.simpleMessage("Set password"),
    "setPasswordNote": MessageLookupByLibrary.simpleMessage(
      "Their open sessions stay until they expire.",
    ),
    "setPoll": MessageLookupByLibrary.simpleMessage("Set poll…"),
    "setRoles": MessageLookupByLibrary.simpleMessage("Set roles"),
    "setRolesNote": MessageLookupByLibrary.simpleMessage(
      "Roles decide what the user reaches (see Grants).",
    ),
    "setSecret": MessageLookupByLibrary.simpleMessage("Set"),
    "setValue": MessageLookupByLibrary.simpleMessage("Set value"),
    "showAnswer": MessageLookupByLibrary.simpleMessage("Show"),
    "showArgs": MessageLookupByLibrary.simpleMessage("Show arguments"),
    "showPassword": MessageLookupByLibrary.simpleMessage("Show password"),
    "showSteps": MessageLookupByLibrary.simpleMessage("Show steps"),
    "signInAccountDisabled": m425,
    "signInAddHandRole": MessageLookupByLibrary.simpleMessage(
      "Add a role by hand",
    ),
    "signInAddLdap": MessageLookupByLibrary.simpleMessage("Add LDAP"),
    "signInAddOidc": MessageLookupByLibrary.simpleMessage("Add OpenID Connect"),
    "signInAdminNote": m426,
    "signInAdminsOnly": MessageLookupByLibrary.simpleMessage(
      "Sign-in is managed by the gateway\'s administrators.",
    ),
    "signInAttrAdd": MessageLookupByLibrary.simpleMessage("Add an attribute"),
    "signInAttrAddNote": MessageLookupByLibrary.simpleMessage(
      "Map a claim or a directory attribute to a name that pages can show. An attribute never gives a right.",
    ),
    "signInAttrCut": m427,
    "signInAttrRemoveNote": MessageLookupByLibrary.simpleMessage(
      "Pages that show it show nothing in its place. The values go from memory at once.",
    ),
    "signInAttrRemoveTitle": m428,
    "signInAttrRow": m429,
    "signInAttrRowNote": m430,
    "signInAttrSource": MessageLookupByLibrary.simpleMessage(
      "Where attributes come from",
    ),
    "signInAttrSourceNote": MessageLookupByLibrary.simpleMessage(
      "The ID token or UserInfo, and the hosts a picture may be fetched from.",
    ),
    "signInAttrSuggest": MessageLookupByLibrary.simpleMessage(
      "Suggest for a provider",
    ),
    "signInAttrSuggestNote": MessageLookupByLibrary.simpleMessage(
      "Adds the usual rows of a provider. Remove the rows you do not want.",
    ),
    "signInAttrsFrom": m431,
    "signInAttrsMemory": MessageLookupByLibrary.simpleMessage(
      "Values are kept in memory only. After a restart they are read again from the provider.",
    ),
    "signInAttrsNone": MessageLookupByLibrary.simpleMessage("none mapped"),
    "signInBusy": MessageLookupByLibrary.simpleMessage(
      "A change is on its way.",
    ),
    "signInCaSet": MessageLookupByLibrary.simpleMessage("its own CA is pinned"),
    "signInCaSystem": MessageLookupByLibrary.simpleMessage(
      "the system\'s roots",
    ),
    "signInCheck": MessageLookupByLibrary.simpleMessage("Check"),
    "signInCheckPerson": MessageLookupByLibrary.simpleMessage("Check a person"),
    "signInCheckPersonFooter": MessageLookupByLibrary.simpleMessage(
      "Turned off in the company directory? Their sessions end at the next check, or at once with Sign out everywhere.",
    ),
    "signInCheckPersonNote": MessageLookupByLibrary.simpleMessage(
      "Where their roles come from, as of their last sign-in.",
    ),
    "signInCheckedAgain": m432,
    "signInClaims": m433,
    "signInColGroups": MessageLookupByLibrary.simpleMessage("Mapped groups"),
    "signInColKind": MessageLookupByLibrary.simpleMessage("Kind"),
    "signInColSecret": MessageLookupByLibrary.simpleMessage("Secret"),
    "signInContinueWith": m434,
    "signInCopyRedirect": MessageLookupByLibrary.simpleMessage(
      "Copy the redirect URI",
    ),
    "signInCopyRedirectNote": MessageLookupByLibrary.simpleMessage(
      "Add it in the IdP\'s app registration.",
    ),
    "signInDecline": MessageLookupByLibrary.simpleMessage("Decline"),
    "signInDirectoryDown": m435,
    "signInDirectoryDownIn": m436,
    "signInDirectoryDownTitle": m437,
    "signInDirectoryOf": m438,
    "signInDiscovery": m439,
    "signInDropHandRole": m440,
    "signInEdit": MessageLookupByLibrary.simpleMessage("Edit the method"),
    "signInEditNote": MessageLookupByLibrary.simpleMessage(
      "Every row but the secret. Saved at once; config, in the audit.",
    ),
    "signInFieldAttrField": MessageLookupByLibrary.simpleMessage(
      "Field of an object claim (OIDC)",
    ),
    "signInFieldAttrFrom": MessageLookupByLibrary.simpleMessage(
      "From (claim or attribute)",
    ),
    "signInFieldAttrName": MessageLookupByLibrary.simpleMessage(
      "Name (a-z, 0-9, _)",
    ),
    "signInFieldAttrPreset": MessageLookupByLibrary.simpleMessage("Provider"),
    "signInFieldAttrSource": MessageLookupByLibrary.simpleMessage("Read from"),
    "signInFieldAttrTransform": MessageLookupByLibrary.simpleMessage(
      "Transform",
    ),
    "signInFieldAttrType": MessageLookupByLibrary.simpleMessage("Type"),
    "signInFieldFor": MessageLookupByLibrary.simpleMessage("For"),
    "signInFieldPictureHosts": MessageLookupByLibrary.simpleMessage(
      "Picture hosts",
    ),
    "signInFieldRole": MessageLookupByLibrary.simpleMessage("Role"),
    "signInFilterDefault": MessageLookupByLibrary.simpleMessage(
      "the gateway\'s default (short name or name@domain)",
    ),
    "signInFilterHint": MessageLookupByLibrary.simpleMessage(
      "Empty: the default, which finds olena.k and olena.k@corp.example.",
    ),
    "signInFor1Day": MessageLookupByLibrary.simpleMessage("1 day"),
    "signInFor30Days": MessageLookupByLibrary.simpleMessage("30 days"),
    "signInFor7Days": MessageLookupByLibrary.simpleMessage("7 days"),
    "signInFromFile": MessageLookupByLibrary.simpleMessage(
      "This method comes from wyrmd.json5; change it there.",
    ),
    "signInFromFilePill": MessageLookupByLibrary.simpleMessage(
      "from wyrmd.json5",
    ),
    "signInGive": MessageLookupByLibrary.simpleMessage("Give"),
    "signInGiveFor": MessageLookupByLibrary.simpleMessage("for"),
    "signInGiveRole": MessageLookupByLibrary.simpleMessage("Give the role"),
    "signInGroupAttrs": MessageLookupByLibrary.simpleMessage("Attributes"),
    "signInGroupConnection": MessageLookupByLibrary.simpleMessage("Connection"),
    "signInGroupMap": MessageLookupByLibrary.simpleMessage(
      "Groups → roles · read at every sign-in",
    ),
    "signInGroupTest": MessageLookupByLibrary.simpleMessage("Test"),
    "signInGroupsMember": MessageLookupByLibrary.simpleMessage(
      "groups that list the person as member",
    ),
    "signInGroupsMemberOf": MessageLookupByLibrary.simpleMessage(
      "from memberOf of the person",
    ),
    "signInGroupsNested": MessageLookupByLibrary.simpleMessage(
      "nested groups too",
    ),
    "signInGroupsOf": m441,
    "signInHandRole": m442,
    "signInHintDirectory": MessageLookupByLibrary.simpleMessage(
      "Your Windows sign-in name, with or without the domain.",
    ),
    "signInHintLocal": m443,
    "signInHintLocalAdmins": m444,
    "signInIdpDown": m445,
    "signInKindLdap": MessageLookupByLibrary.simpleMessage("LDAP"),
    "signInKindLocal": MessageLookupByLibrary.simpleMessage("Local account"),
    "signInKindLocalAdmin": MessageLookupByLibrary.simpleMessage(
      "Local administrator",
    ),
    "signInKindOidc": MessageLookupByLibrary.simpleMessage("OpenID Connect"),
    "signInLastSignIn": m446,
    "signInLoading": MessageLookupByLibrary.simpleMessage(
      "Reading the sign-in methods…",
    ),
    "signInLocalAdmins": MessageLookupByLibrary.simpleMessage(
      "Administrators only (default with a company method)",
    ),
    "signInLocalAdminsNote": MessageLookupByLibrary.simpleMessage(
      "Local accounts with the admin role still log in; everyone else uses the company sign-in. Keep it for when the internet or the directory is down.",
    ),
    "signInLocalEveryone": MessageLookupByLibrary.simpleMessage(
      "Everyone with a local account",
    ),
    "signInLocalEveryoneNote": MessageLookupByLibrary.simpleMessage(
      "Local accounts work beside the company sign-in. Use while moving people over.",
    ),
    "signInLocalLink": MessageLookupByLibrary.simpleMessage("Local account"),
    "signInLocalLinkAdmin": MessageLookupByLibrary.simpleMessage(
      "Local administrator account",
    ),
    "signInLocalNobody": MessageLookupByLibrary.simpleMessage("Nobody"),
    "signInLocalNobodyNote": MessageLookupByLibrary.simpleMessage(
      "Needs a directory on the plant network that answers.",
    ),
    "signInLocalNobodyRefused": MessageLookupByLibrary.simpleMessage(
      "Add an LDAP method first: a browser sign-in alone would lock everyone out without internet.",
    ),
    "signInLocalNobodyWarning": m447,
    "signInLocalNotAllowed": m448,
    "signInLocalTitle": MessageLookupByLibrary.simpleMessage(
      "Who may use a local account",
    ),
    "signInLocalUser": MessageLookupByLibrary.simpleMessage("Local user"),
    "signInMapEdit": m449,
    "signInMapGroup": MessageLookupByLibrary.simpleMessage("Map a group"),
    "signInMapGroupField": MessageLookupByLibrary.simpleMessage(
      "Group (name or id)",
    ),
    "signInMapNote": MessageLookupByLibrary.simpleMessage(
      "No mapped group → no role; the person can ask (Requests).",
    ),
    "signInMapRemoveChoice": MessageLookupByLibrary.simpleMessage(
      "no role (remove the row)",
    ),
    "signInMapRow": m450,
    "signInMethodsNote": MessageLookupByLibrary.simpleMessage(
      "Pick a method to see its rows, test it and map its groups.",
    ),
    "signInMethodsTitle": MessageLookupByLibrary.simpleMessage(
      "Sign-in methods",
    ),
    "signInNameClash": m451,
    "signInNewer": m452,
    "signInNoEnd": MessageLookupByLibrary.simpleMessage("no end"),
    "signInNoMethods": MessageLookupByLibrary.simpleMessage(
      "No company sign-in yet. Add OpenID Connect or LDAP.",
    ),
    "signInNoPublicUrl": MessageLookupByLibrary.simpleMessage(
      "The gateway has no public URL yet (gateway.public_url).",
    ),
    "signInNoRequests": MessageLookupByLibrary.simpleMessage(
      "Nobody asks for access.",
    ),
    "signInNoRoles": MessageLookupByLibrary.simpleMessage("no role"),
    "signInNote": m453,
    "signInNoteLocal": MessageLookupByLibrary.simpleMessage("local accounts"),
    "signInNoteLocalAdmins": MessageLookupByLibrary.simpleMessage(
      "local administrators",
    ),
    "signInOffPill": MessageLookupByLibrary.simpleMessage("off"),
    "signInOffTag": MessageLookupByLibrary.simpleMessage("off"),
    "signInOpenAgain": MessageLookupByLibrary.simpleMessage(
      "Open the browser again",
    ),
    "signInOrPassword": MessageLookupByLibrary.simpleMessage(
      "or with a password",
    ),
    "signInPersonByHand": MessageLookupByLibrary.simpleMessage("Added by hand"),
    "signInPersonEffective": MessageLookupByLibrary.simpleMessage("Effective"),
    "signInPersonFromGroups": MessageLookupByLibrary.simpleMessage(
      "From groups",
    ),
    "signInPersonGroups": MessageLookupByLibrary.simpleMessage("Groups"),
    "signInPersonName": MessageLookupByLibrary.simpleMessage("Name"),
    "signInPersonSource": MessageLookupByLibrary.simpleMessage("Source"),
    "signInPictureHostsHint": MessageLookupByLibrary.simpleMessage(
      "One https host per line. None: no picture is fetched.",
    ),
    "signInPictureHostsNone": MessageLookupByLibrary.simpleMessage(
      "none: no picture is fetched",
    ),
    "signInQuoted": m454,
    "signInReachesSys": MessageLookupByLibrary.simpleMessage("reaches sys"),
    "signInRecheck": m455,
    "signInRemove": MessageLookupByLibrary.simpleMessage("Remove the method"),
    "signInRemoveNote": MessageLookupByLibrary.simpleMessage(
      "Who signed in with it keeps the account record and can no longer sign in.",
    ),
    "signInRemoveTitle": m456,
    "signInReplaceNote": MessageLookupByLibrary.simpleMessage(
      "Set at once and sealed on the gateway; never shown again.",
    ),
    "signInReplacePassword": MessageLookupByLibrary.simpleMessage(
      "Replace the password",
    ),
    "signInReplaceSecret": MessageLookupByLibrary.simpleMessage(
      "Replace the client secret",
    ),
    "signInRequestDeclined": m457,
    "signInRequestExpired": MessageLookupByLibrary.simpleMessage(
      "Nobody answered in 7 days",
    ),
    "signInRequestGiven": m458,
    "signInRequestsNote": MessageLookupByLibrary.simpleMessage(
      "A role given here is added by hand: it stays when the person’s groups change, until the date you chose or until you remove it. A request nobody answers ends after 7 days; the person may ask again.",
    ),
    "signInRequestsTitle": m459,
    "signInRowAttrs": MessageLookupByLibrary.simpleMessage("Attributes"),
    "signInRowBindDn": MessageLookupByLibrary.simpleMessage("Service account"),
    "signInRowBindPassword": MessageLookupByLibrary.simpleMessage(
      "Its password",
    ),
    "signInRowCa": MessageLookupByLibrary.simpleMessage("CA"),
    "signInRowCaPem": MessageLookupByLibrary.simpleMessage(
      "CA certificate (PEM)",
    ),
    "signInRowClaims": MessageLookupByLibrary.simpleMessage("Claims"),
    "signInRowClientId": MessageLookupByLibrary.simpleMessage("Client ID"),
    "signInRowGroupBase": MessageLookupByLibrary.simpleMessage("Groups base"),
    "signInRowGroups": MessageLookupByLibrary.simpleMessage("Groups"),
    "signInRowGroupsBy": MessageLookupByLibrary.simpleMessage(
      "How groups are read",
    ),
    "signInRowGroupsClaim": MessageLookupByLibrary.simpleMessage(
      "Claim of the groups",
    ),
    "signInRowId": MessageLookupByLibrary.simpleMessage("Id"),
    "signInRowIssuer": MessageLookupByLibrary.simpleMessage("Issuer"),
    "signInRowLabel": MessageLookupByLibrary.simpleMessage("Label"),
    "signInRowNameClaim": MessageLookupByLibrary.simpleMessage(
      "Claim of the name",
    ),
    "signInRowNested": MessageLookupByLibrary.simpleMessage("Nested groups"),
    "signInRowPictureHosts": MessageLookupByLibrary.simpleMessage(
      "Picture hosts",
    ),
    "signInRowReauthDays": MessageLookupByLibrary.simpleMessage(
      "Sign in again every, days",
    ),
    "signInRowRecheck": MessageLookupByLibrary.simpleMessage("Check again"),
    "signInRowRecheckH": MessageLookupByLibrary.simpleMessage(
      "Check again every, hours",
    ),
    "signInRowRedirect": MessageLookupByLibrary.simpleMessage("Redirect URI"),
    "signInRowScopes": MessageLookupByLibrary.simpleMessage("Scopes"),
    "signInRowSecret": MessageLookupByLibrary.simpleMessage("Client secret"),
    "signInRowServers": MessageLookupByLibrary.simpleMessage(
      "Servers, in order",
    ),
    "signInRowTimeout": MessageLookupByLibrary.simpleMessage("Time-out"),
    "signInRowTimeoutS": MessageLookupByLibrary.simpleMessage(
      "Time-out per server, seconds",
    ),
    "signInRowTls": MessageLookupByLibrary.simpleMessage("TLS"),
    "signInRowUserBase": MessageLookupByLibrary.simpleMessage("Users base"),
    "signInRowUserFilter": MessageLookupByLibrary.simpleMessage("Find filter"),
    "signInSecretNotSet": MessageLookupByLibrary.simpleMessage("not set"),
    "signInSecretSet": m460,
    "signInSecretSetNoDate": MessageLookupByLibrary.simpleMessage("set"),
    "signInServersHint": MessageLookupByLibrary.simpleMessage(
      "One per line: ldaps://dc1.corp.example",
    ),
    "signInSignOutConfirm": MessageLookupByLibrary.simpleMessage("Sign out"),
    "signInSignOutEverywhere": MessageLookupByLibrary.simpleMessage(
      "Sign out everywhere",
    ),
    "signInSignOutNote": MessageLookupByLibrary.simpleMessage(
      "Every session of this person ends now, on every device.",
    ),
    "signInSignOutTitle": m461,
    "signInSourceLocal": MessageLookupByLibrary.simpleMessage("local account"),
    "signInSsoCancelled": MessageLookupByLibrary.simpleMessage(
      "The sign-in in the browser was cancelled. Nothing was opened.",
    ),
    "signInSsoNoAnswer": m462,
    "signInSsoRefused": m463,
    "signInStepBind": MessageLookupByLibrary.simpleMessage(
      "Service account bind",
    ),
    "signInStepClientSecret": MessageLookupByLibrary.simpleMessage(
      "Client secret",
    ),
    "signInStepConnect": MessageLookupByLibrary.simpleMessage("Connect"),
    "signInStepDiscovery": MessageLookupByLibrary.simpleMessage("Discovery"),
    "signInStepFind": MessageLookupByLibrary.simpleMessage("Find the user"),
    "signInStepGroups": MessageLookupByLibrary.simpleMessage("Read the groups"),
    "signInStepKeys": MessageLookupByLibrary.simpleMessage("Signing keys"),
    "signInStepRedirectUri": MessageLookupByLibrary.simpleMessage(
      "Redirect URI",
    ),
    "signInStepTime": m464,
    "signInStepUserBind": MessageLookupByLibrary.simpleMessage(
      "Bind as the user",
    ),
    "signInTestAsYou": MessageLookupByLibrary.simpleMessage(
      "Sign in as you to test",
    ),
    "signInTestAsYouNote": MessageLookupByLibrary.simpleMessage(
      "Opens the browser; nothing about your session changes.",
    ),
    "signInTestAttrs": MessageLookupByLibrary.simpleMessage(
      "Attributes as mapped",
    ),
    "signInTestClaims": MessageLookupByLibrary.simpleMessage(
      "Claims of the ID token",
    ),
    "signInTestConnection": MessageLookupByLibrary.simpleMessage(
      "Test the connection",
    ),
    "signInTestConnectionNote": MessageLookupByLibrary.simpleMessage(
      "Checks every step the gateway can without a person.",
    ),
    "signInTestNames": MessageLookupByLibrary.simpleMessage(
      "Attributes on the entry",
    ),
    "signInTestOf": m465,
    "signInTestPartly": m466,
    "signInTestPassword": MessageLookupByLibrary.simpleMessage(
      "Password (optional)",
    ),
    "signInTestUser": MessageLookupByLibrary.simpleMessage("Test with a user"),
    "signInTestUserNote": MessageLookupByLibrary.simpleMessage(
      "A name, and a password if you want the bind checked too.",
    ),
    "signInTimeout": m467,
    "signInTurnOff": MessageLookupByLibrary.simpleMessage(
      "Turn the method off",
    ),
    "signInTurnOffConfirm": MessageLookupByLibrary.simpleMessage("Turn off"),
    "signInTurnOffNote": MessageLookupByLibrary.simpleMessage(
      "Its button goes from the log-in page and the people who signed in with it are signed out. The method, its groups and its secret stay.",
    ),
    "signInTurnOffTitle": m468,
    "signInTurnOn": MessageLookupByLibrary.simpleMessage("Turn the method on"),
    "signInTurnOnNote": MessageLookupByLibrary.simpleMessage(
      "Its button comes back on the log-in page.",
    ),
    "signInUntil": m469,
    "signInUse": m470,
    "signInUserOf": m471,
    "signInWaitAccepted": m472,
    "signInWaitIdp": m473,
    "signInWaitNote": m474,
    "signInWaitOpened": m475,
    "signInWaitSession": m476,
    "signInWaitTitle": MessageLookupByLibrary.simpleMessage(
      "Finish signing in in your browser",
    ),
    "signInWayLocal": MessageLookupByLibrary.simpleMessage("a local account"),
    "signInWayLocalAdmin": MessageLookupByLibrary.simpleMessage(
      "a local administrator account",
    ),
    "signInWayPassword": m477,
    "signInWouldGet": m478,
    "signOut": MessageLookupByLibrary.simpleMessage("Sign out"),
    "signingIn": MessageLookupByLibrary.simpleMessage("Signing in…"),
    "siteRelayedBelow": MessageLookupByLibrary.simpleMessage(
      "Site relayed below",
    ),
    "sitesAround": m479,
    "sitesSubtitle": m480,
    "sizeBytes": m481,
    "sizeChars": m482,
    "sizeColumns": m483,
    "sizeItems": m484,
    "sizeKeys": m485,
    "sizeLines": m486,
    "sizeRows": m487,
    "stage": MessageLookupByLibrary.simpleMessage("Stage"),
    "stagedActionNote": MessageLookupByLibrary.simpleMessage(
      "Stage puts it into Review and apply with your other edits.",
    ),
    "stagedChanges": m488,
    "stagedNote": MessageLookupByLibrary.simpleMessage(
      "Nothing is written until you apply. Each change runs with your own rights.",
    ),
    "stagedWas": m489,
    "stale": MessageLookupByLibrary.simpleMessage("stale"),
    "staleAway": m490,
    "staleAwayNoAge": m491,
    "staleCached": m492,
    "standbyAnswersAt": MessageLookupByLibrary.simpleMessage(
      "Its standby answers at",
    ),
    "standbyGateway": MessageLookupByLibrary.simpleMessage("Standby gateway"),
    "standbyIs": m493,
    "stateConnected": MessageLookupByLibrary.simpleMessage("Connected"),
    "stateFailed": MessageLookupByLibrary.simpleMessage("Failed"),
    "stateInstalled": MessageLookupByLibrary.simpleMessage("Installed"),
    "stateOffline": MessageLookupByLibrary.simpleMessage("Offline"),
    "stateStarting": MessageLookupByLibrary.simpleMessage("Starting"),
    "stateStopped": MessageLookupByLibrary.simpleMessage("Stopped"),
    "stateStopping": MessageLookupByLibrary.simpleMessage("Stopping"),
    "stateUnknown": MessageLookupByLibrary.simpleMessage("unknown"),
    "stateWaiting": MessageLookupByLibrary.simpleMessage("Waiting"),
    "stepBring": MessageLookupByLibrary.simpleMessage("Bring"),
    "stepByAgent": MessageLookupByLibrary.simpleMessage(
      "runs with the agent\'s key: this mode needs no person for it, and it cannot be left out",
    ),
    "stepCheck": MessageLookupByLibrary.simpleMessage("Check"),
    "stepChecking": MessageLookupByLibrary.simpleMessage(
      "Checking user and password",
    ),
    "stepChoose": MessageLookupByLibrary.simpleMessage("Choose"),
    "stepInstall": MessageLookupByLibrary.simpleMessage("Install"),
    "stepLeftOut": MessageLookupByLibrary.simpleMessage(
      "left out: it will not run",
    ),
    "stepOf": m494,
    "stepReaching": m495,
    "stepReading": MessageLookupByLibrary.simpleMessage(
      "Reading your role and sites",
    ),
    "stepSkippedNeeds": m496,
    "stepUpAddUser": m497,
    "stepUpChange": m498,
    "stepUpConfirm": MessageLookupByLibrary.simpleMessage("Confirm"),
    "stepUpConfirmWith": m499,
    "stepUpDevice": m500,
    "stepUpDisableUser": m501,
    "stepUpEnableUser": m502,
    "stepUpKeyGone": m503,
    "stepUpLead": m504,
    "stepUpPasswordOnly": m505,
    "stepUpRefused": m506,
    "stepUpRemoveDevice": MessageLookupByLibrary.simpleMessage("remove device"),
    "stepUpRemoveUser": m507,
    "stepUpSet": m508,
    "stepUpSetPassword": m509,
    "stepUpSetRoles": m510,
    "stepUpStopped": m511,
    "stepUpTitle": MessageLookupByLibrary.simpleMessage("Confirm it is you"),
    "stepUpWaiting": m512,
    "stepWhere": MessageLookupByLibrary.simpleMessage("Where it runs"),
    "stopRecording": MessageLookupByLibrary.simpleMessage("Stop recording"),
    "stoppedAt": m513,
    "stoppedAtCode": m514,
    "stoppedNote": m515,
    "studioAbout": m516,
    "studioSignedInHere": MessageLookupByLibrary.simpleMessage(
      "Studio is signed in here",
    ),
    "studioVersion": m517,
    "suggestPick": MessageLookupByLibrary.simpleMessage("Choose a value"),
    "sysActiveNote": MessageLookupByLibrary.simpleMessage(
      "Serves links, flows, the gateway and peers. Answers `sys/replication/**` for its standby.",
    ),
    "sysAdminOnly": MessageLookupByLibrary.simpleMessage("sys/**, admin only"),
    "sysArbiterLease": MessageLookupByLibrary.simpleMessage("Arbiter lease"),
    "sysAround": MessageLookupByLibrary.simpleMessage("Around (UTC)"),
    "sysAroundBad": MessageLookupByLibrary.simpleMessage(
      "Type a time as hh:mm or hh:mm:ss.",
    ),
    "sysAroundClear": MessageLookupByLibrary.simpleMessage("Show every time"),
    "sysAroundHint": MessageLookupByLibrary.simpleMessage("hh:mm:ss"),
    "sysAttnAcl": m518,
    "sysAttnAclDetail": m519,
    "sysAttnBehind": m520,
    "sysAttnBehindDetail": m521,
    "sysAttnBehindPlain": MessageLookupByLibrary.simpleMessage(
      "standby_lag is above 0: a takeover now loses records",
    ),
    "sysAttnBroker": m522,
    "sysAttnBrokerPlain": MessageLookupByLibrary.simpleMessage(
      "A downstream broker",
    ),
    "sysAttnBrokerRelays": m523,
    "sysAttnFork": MessageLookupByLibrary.simpleMessage(
      "The standby moved a fork aside",
    ),
    "sysAttnLinkDetail": m524,
    "sysAttnLinkFailed": m525,
    "sysAttnNoStandby": MessageLookupByLibrary.simpleMessage(
      "No standby follows this broker",
    ),
    "sysAttnNoStandbyDetail": MessageLookupByLibrary.simpleMessage(
      "standby_connected is 0",
    ),
    "sysAttnNotRead": m526,
    "sysAttnOpenAudit": MessageLookupByLibrary.simpleMessage("Open Audit ›"),
    "sysAttnOpenAvail": MessageLookupByLibrary.simpleMessage(
      "Open Availability ›",
    ),
    "sysAttnOpenLinks": MessageLookupByLibrary.simpleMessage("Open in Links ›"),
    "sysAttnOpenQuarantine": MessageLookupByLibrary.simpleMessage(
      "Open Quarantine ›",
    ),
    "sysAttnOpenRequests": MessageLookupByLibrary.simpleMessage(
      "Open Requests ›",
    ),
    "sysAttnOpenSites": MessageLookupByLibrary.simpleMessage("Open in Sites ›"),
    "sysAttnQuarantine": m527,
    "sysAttnQuarantineDetail": m528,
    "sysAttnQuarantineSince": m529,
    "sysAttnRequests": m530,
    "sysAttnRequestsDetail": MessageLookupByLibrary.simpleMessage(
      "Signed in with a company account and no role yet; they wait for an answer",
    ),
    "sysBackup": MessageLookupByLibrary.simpleMessage("Back up and restore"),
    "sysBackupNote": m531,
    "sysBackupNoteNoSize": MessageLookupByLibrary.simpleMessage(
      "Everything the broker owns is in its `data_dir`. Studio does not take backups: they hold the site\'s keys and are made on the host. The steps, ready to copy:",
    ),
    "sysBackupWarning": MessageLookupByLibrary.simpleMessage(
      "A backup holds the site CA and the gateway key: whoever reads it is an administrator. Encrypt it and keep it where only the broker\'s administrators can read it.",
    ),
    "sysBannerBehind": MessageLookupByLibrary.simpleMessage(
      "The standby is behind",
    ),
    "sysBannerBoth": MessageLookupByLibrary.simpleMessage(
      "The standby is behind and moved a fork aside",
    ),
    "sysBannerFork": MessageLookupByLibrary.simpleMessage(
      "The standby moved a fork aside",
    ),
    "sysBannerForks": m532,
    "sysBannerLag": m533,
    "sysBrokerAll": MessageLookupByLibrary.simpleMessage("broker (all)"),
    "sysBrokerLogLevel": MessageLookupByLibrary.simpleMessage(
      "Broker log level",
    ),
    "sysBytes": MessageLookupByLibrary.simpleMessage("Bytes"),
    "sysClear": m534,
    "sysClearAsk": MessageLookupByLibrary.simpleMessage(
      "Clear these disconnected links?",
    ),
    "sysClearAskBody": m535,
    "sysClearBoard": m536,
    "sysClearConfirm": MessageLookupByLibrary.simpleMessage("Clear"),
    "sysClearFooter": MessageLookupByLibrary.simpleMessage(
      "`sys/~act/clear_conns` · config · asks before it runs",
    ),
    "sysClearNone": MessageLookupByLibrary.simpleMessage(
      "Clear disconnected links…",
    ),
    "sysClearOne": MessageLookupByLibrary.simpleMessage(
      "Clear 1 disconnected link…",
    ),
    "sysCleared": m537,
    "sysClearedNone": MessageLookupByLibrary.simpleMessage(
      "The broker removed no link.",
    ),
    "sysCmdBackup": MessageLookupByLibrary.simpleMessage(
      "Back up (broker stopped)",
    ),
    "sysCmdBackupNote": MessageLookupByLibrary.simpleMessage(
      "Consistent and simplest. With a filesystem snapshot (LVM, btrfs, ZFS) the broker can keep running.",
    ),
    "sysCmdCheck": MessageLookupByLibrary.simpleMessage(
      "Before a restart with a changed file",
    ),
    "sysCmdCheckNote": MessageLookupByLibrary.simpleMessage(
      "The configuration parses and validates; exit code 1 otherwise.",
    ),
    "sysCmdVerify": MessageLookupByLibrary.simpleMessage("Check a copy"),
    "sysCmdVerifyNote": MessageLookupByLibrary.simpleMessage(
      "Checks every control-plane store offline: CRC, HMAC chain, anchors. Run it on the restored data_dir before a start.",
    ),
    "sysCollecting": MessageLookupByLibrary.simpleMessage("Collecting…"),
    "sysCommandCopied": MessageLookupByLibrary.simpleMessage("Commands copied"),
    "sysCopy": MessageLookupByLibrary.simpleMessage("Copy"),
    "sysCopyCommand": m538,
    "sysDownstream": MessageLookupByLibrary.simpleMessage("Downstream"),
    "sysElsewhere": MessageLookupByLibrary.simpleMessage(
      "Also broker settings, kept where they are used:",
    ),
    "sysElsewhereAccess": MessageLookupByLibrary.simpleMessage(
      "Roles and grants › Access",
    ),
    "sysElsewhereHistory": MessageLookupByLibrary.simpleMessage(
      "Retention and purge › History",
    ),
    "sysElsewhereLinks": MessageLookupByLibrary.simpleMessage(
      "Admission of new links › Links › Quarantine",
    ),
    "sysElsewhereSites": MessageLookupByLibrary.simpleMessage(
      "Tokens for sites below › Sites",
    ),
    "sysEvery5s": MessageLookupByLibrary.simpleMessage("every 5 s"),
    "sysFactLiveliness": MessageLookupByLibrary.simpleMessage("Liveliness"),
    "sysFactSite": MessageLookupByLibrary.simpleMessage("Site"),
    "sysFilter": MessageLookupByLibrary.simpleMessage("Filter"),
    "sysFilterHint": MessageLookupByLibrary.simpleMessage(
      "text in the target or message",
    ),
    "sysFlow": MessageLookupByLibrary.simpleMessage(
      "WAL, files, storage, history",
    ),
    "sysForks": MessageLookupByLibrary.simpleMessage("Forks moved aside"),
    "sysFrames": MessageLookupByLibrary.simpleMessage("Frames"),
    "sysGetLog": MessageLookupByLibrary.simpleMessage("Get log"),
    "sysGroupLinks": MessageLookupByLibrary.simpleMessage("Links and sites"),
    "sysGroupProcess": MessageLookupByLibrary.simpleMessage("Process and disk"),
    "sysGuideCopied": m539,
    "sysGuideLink": MessageLookupByLibrary.simpleMessage(
      "Guide: docs/operations.md › Warm standby ›",
    ),
    "sysHeld": MessageLookupByLibrary.simpleMessage("What the standby holds"),
    "sysHeldControl": MessageLookupByLibrary.simpleMessage("Control plane"),
    "sysHeldControlNote": MessageLookupByLibrary.simpleMessage(
      "Registry, flow definitions and gateway users: the WAL records themselves, checked against the HMAC chain.",
    ),
    "sysHeldHistory": MessageLookupByLibrary.simpleMessage("History"),
    "sysHeldHistoryNote": MessageLookupByLibrary.simpleMessage(
      "Every series’ rows from the change journal, written into the standby’s own day files.",
    ),
    "sysHeldSecrets": MessageLookupByLibrary.simpleMessage(
      "Secrets and link data",
    ),
    "sysHeldSecretsNote": MessageLookupByLibrary.simpleMessage(
      "secrets.bin, link tokens, link data_dirs and packages: sealed parts of 1 MiB, files up to 64 MiB, removed when gone here.",
    ),
    "sysHeldStorage": MessageLookupByLibrary.simpleMessage("Broker storage"),
    "sysHeldStorageNote": MessageLookupByLibrary.simpleMessage(
      "The storage change journal, applied into the standby’s own storage (full tree beyond 20,000 changes).",
    ),
    "sysIn": MessageLookupByLibrary.simpleMessage("in"),
    "sysLag": MessageLookupByLibrary.simpleMessage("Lag"),
    "sysLevelMore": MessageLookupByLibrary.simpleMessage(
      "Level and more severe",
    ),
    "sysLines": MessageLookupByLibrary.simpleMessage("Lines"),
    "sysLinkSource": m540,
    "sysLogCopied": m541,
    "sysLogInvalid": m542,
    "sysLogLevelNote": MessageLookupByLibrary.simpleMessage(
      "Staged in Review and apply; once applied it takes effect at once, no restart, and replaces `RUST_LOG`. Zenoh stays at warn below trace. Values and tokens are never logged below trace. A link\'s own level: Links › the link › Log.",
    ),
    "sysLogNeedsConfig": MessageLookupByLibrary.simpleMessage(
      "The log is read with config on sys.",
    ),
    "sysLogNotSaved": MessageLookupByLibrary.simpleMessage(
      "Cannot save the log",
    ),
    "sysLogSaved": m543,
    "sysLogSummary": m544,
    "sysLogSummaryAround": m545,
    "sysLogSummaryNone": MessageLookupByLibrary.simpleMessage(
      "`sys/~act/get_log` · config",
    ),
    "sysMessages": MessageLookupByLibrary.simpleMessage("Messages"),
    "sysMetaStarted": m546,
    "sysNeedsLook": m547,
    "sysNeedsLookNote": MessageLookupByLibrary.simpleMessage(
      "From the broker\'s own values. Each opens the screen where it is fixed.",
    ),
    "sysNoLines": MessageLookupByLibrary.simpleMessage(
      "No lines at this level.",
    ),
    "sysNoLinesAround": m548,
    "sysNoProfiles": MessageLookupByLibrary.simpleMessage("No profiles."),
    "sysNoStale": MessageLookupByLibrary.simpleMessage(
      "No disconnected links.",
    ),
    "sysNoStandbyBody": MessageLookupByLibrary.simpleMessage(
      "`sys/standby_connected` is 0. Either no warm standby is configured, or the one configured cannot reach this broker. If this host fails, the site stops until it is back; links on other machines walk to their next endpoint only if they have one.",
    ),
    "sysNoStandbyStep1": MessageLookupByLibrary.simpleMessage(
      "1. Copy the keys to the second host: `wyrmd keys export` here, `wyrmd keys import` there.",
    ),
    "sysNoStandbyStep2": m549,
    "sysNoStandbyStep3": MessageLookupByLibrary.simpleMessage(
      "3. Start the second host; this tab shows it within a second.",
    ),
    "sysNoStandbySteps": MessageLookupByLibrary.simpleMessage(
      "To add one (on the hosts, not in Studio)",
    ),
    "sysNoStandbyTitle": MessageLookupByLibrary.simpleMessage(
      "No standby is following this broker",
    ),
    "sysNotConnected": MessageLookupByLibrary.simpleMessage("not connected"),
    "sysNothing": MessageLookupByLibrary.simpleMessage("Nothing needs a look."),
    "sysNothingToClear": MessageLookupByLibrary.simpleMessage(
      "No disconnected links to clear",
    ),
    "sysNow": m550,
    "sysOfTotal": m551,
    "sysOpenAuditRecord": MessageLookupByLibrary.simpleMessage(
      "Open the audit record ›",
    ),
    "sysOut": MessageLookupByLibrary.simpleMessage("out"),
    "sysPackages": MessageLookupByLibrary.simpleMessage("Packages"),
    "sysProfileFile": m552,
    "sysProfileName": MessageLookupByLibrary.simpleMessage("Name"),
    "sysProfileNameHint": MessageLookupByLibrary.simpleMessage(
      "<vendor>:<model>",
    ),
    "sysProfilePut": m553,
    "sysProfileRemoved": m554,
    "sysProfiles": MessageLookupByLibrary.simpleMessage("Device profiles"),
    "sysProfilesFooter": MessageLookupByLibrary.simpleMessage(
      "`sys/profiles` › Put Profile, Remove Profile · config",
    ),
    "sysProfilesNote": MessageLookupByLibrary.simpleMessage(
      "Models served as `pub/<vendor>:<model>`: points, units and ranges that links and the assistant inherit.",
    ),
    "sysProfilesUnlisted": m555,
    "sysPulled": MessageLookupByLibrary.simpleMessage("pulled every 1 s"),
    "sysPut": MessageLookupByLibrary.simpleMessage("Put profile"),
    "sysPutProfile": MessageLookupByLibrary.simpleMessage("Put profile…"),
    "sysRecords": MessageLookupByLibrary.simpleMessage("records"),
    "sysRemove": MessageLookupByLibrary.simpleMessage("Remove"),
    "sysRemoveProfile": m556,
    "sysRemoveProfileAsk": m557,
    "sysRunningActive": MessageLookupByLibrary.simpleMessage(
      "Running · active",
    ),
    "sysSaveLog": MessageLookupByLibrary.simpleMessage("Save as .log"),
    "sysSecondsLeft": MessageLookupByLibrary.simpleMessage("s left"),
    "sysSinceStart": MessageLookupByLibrary.simpleMessage("since start"),
    "sysSource": MessageLookupByLibrary.simpleMessage("Source"),
    "sysStale": MessageLookupByLibrary.simpleMessage("Disconnected links"),
    "sysStaleNote": MessageLookupByLibrary.simpleMessage(
      "Links admitted at runtime that run on other machines and are not connected now. Clearing removes them from the registry; their ids are retired and cannot be used again.",
    ),
    "sysStaleRow": m558,
    "sysStandbyBehind": MessageLookupByLibrary.simpleMessage(
      "Standby · behind",
    ),
    "sysStandbyConnected": MessageLookupByLibrary.simpleMessage(
      "Standby connected",
    ),
    "sysStandbyFollowing": MessageLookupByLibrary.simpleMessage(
      "Standby · following",
    ),
    "sysStandbyNote": MessageLookupByLibrary.simpleMessage(
      "Same keys, own `data_dir`. Takes over only if this broker stops answering and a witness still answers it.",
    ),
    "sysSubAcl": MessageLookupByLibrary.simpleMessage(
      "since the router started · open Audit",
    ),
    "sysSubAudit": MessageLookupByLibrary.simpleMessage(
      "who did what · open Audit",
    ),
    "sysSubCpu": MessageLookupByLibrary.simpleMessage("100 = one core"),
    "sysSubData": m559,
    "sysSubDisk": MessageLookupByLibrary.simpleMessage(
      "on the data_dir file system",
    ),
    "sysSubFollows": MessageLookupByLibrary.simpleMessage(
      "follows this broker over the peer link",
    ),
    "sysSubForks": MessageLookupByLibrary.simpleMessage(
      "after a healed split · audit standby_forked",
    ),
    "sysSubForksNone": MessageLookupByLibrary.simpleMessage(
      "no split since this broker started",
    ),
    "sysSubLag": MessageLookupByLibrary.simpleMessage(
      "not on the standby yet: a takeover now loses them",
    ),
    "sysSubLagNone": MessageLookupByLibrary.simpleMessage(
      "the standby has every registry record",
    ),
    "sysSubLease": MessageLookupByLibrary.simpleMessage(
      "renewed by the lease arbiter",
    ),
    "sysSubLeaseLate": MessageLookupByLibrary.simpleMessage(
      "renewing late: check the arbiter host",
    ),
    "sysSubLinkFailed": m560,
    "sysSubMemory": MessageLookupByLibrary.simpleMessage("resident"),
    "sysSubNoArbiter": MessageLookupByLibrary.simpleMessage(
      "no arbiter configured",
    ),
    "sysSubOpenHistory": MessageLookupByLibrary.simpleMessage("open History"),
    "sysSubOpenLinks": MessageLookupByLibrary.simpleMessage("open Links"),
    "sysSubOpenQuarantine": MessageLookupByLibrary.simpleMessage(
      "open Quarantine",
    ),
    "sysSubOpenSites": MessageLookupByLibrary.simpleMessage("open Sites"),
    "sysSubPackages": MessageLookupByLibrary.simpleMessage(
      "installed link packages",
    ),
    "sysSubPeer": m561,
    "sysSubSessions": MessageLookupByLibrary.simpleMessage(
      "network sessions; gateway users not counted",
    ),
    "sysSubWaits": m562,
    "sysTabAvailability": MessageLookupByLibrary.simpleMessage("Availability"),
    "sysTabLog": MessageLookupByLibrary.simpleMessage("Log"),
    "sysTabMaintenance": MessageLookupByLibrary.simpleMessage("Maintenance"),
    "sysTabOverview": MessageLookupByLibrary.simpleMessage("Overview"),
    "sysTabsLabel": MessageLookupByLibrary.simpleMessage("System sections"),
    "sysThisActive": MessageLookupByLibrary.simpleMessage(
      "This broker · active",
    ),
    "sysThisBroker": MessageLookupByLibrary.simpleMessage("This broker"),
    "sysTraffic": MessageLookupByLibrary.simpleMessage("Router traffic"),
    "sysTrafficDescribe": m563,
    "sysTrafficNote": MessageLookupByLibrary.simpleMessage(
      "Sampled from the `sys` rates while Studio is open (the broker keeps no history of them). Network sessions only: embedded links and gateway users talk in-process and are not counted.",
    ),
    "sysUnitConnected": MessageLookupByLibrary.simpleMessage("connected"),
    "sysUnreachable": MessageLookupByLibrary.simpleMessage("Unreachable"),
    "sysUpstream": MessageLookupByLibrary.simpleMessage("Upstream"),
    "sysWriteFailed": MessageLookupByLibrary.simpleMessage(
      "The system did not write the file. The log of Studio says why.",
    ),
    "sysWriteNoAccess": MessageLookupByLibrary.simpleMessage(
      "The system does not let Studio write there.",
    ),
    "sysWriteNoRoom": MessageLookupByLibrary.simpleMessage("The disk is full."),
    "systemFooter": MessageLookupByLibrary.simpleMessage(
      "wyrmd.json5 states the intent at first start; everything changed here since lives in its write-ahead log.",
    ),
    "tabActions": MessageLookupByLibrary.simpleMessage("Actions"),
    "tabAudit": MessageLookupByLibrary.simpleMessage("Audit"),
    "tabContents": MessageLookupByLibrary.simpleMessage("Contents"),
    "tabGrants": MessageLookupByLibrary.simpleMessage("Grants"),
    "tabHistory": MessageLookupByLibrary.simpleMessage("History"),
    "tabParameters": MessageLookupByLibrary.simpleMessage("Parameters"),
    "tabPoints": MessageLookupByLibrary.simpleMessage("Points"),
    "tabSignIn": MessageLookupByLibrary.simpleMessage("Sign-in"),
    "tabUsers": MessageLookupByLibrary.simpleMessage("Users"),
    "tableAddColumn": MessageLookupByLibrary.simpleMessage("Add column"),
    "tableAddRow": MessageLookupByLibrary.simpleMessage("Add row"),
    "tableFilter": MessageLookupByLibrary.simpleMessage("Filter rows"),
    "tableFiltered": m564,
    "tableMore": MessageLookupByLibrary.simpleMessage("More"),
    "tableNoColumns": MessageLookupByLibrary.simpleMessage(
      "a table with no columns",
    ),
    "tableNoColumnsEdit": MessageLookupByLibrary.simpleMessage(
      "No columns yet. Add one with Add column.",
    ),
    "tableNoRows": MessageLookupByLibrary.simpleMessage("No rows"),
    "tableRefusedBytes": MessageLookupByLibrary.simpleMessage(
      "Refused: the cells of a table hold at most 512 KiB.",
    ),
    "tableRefusedColumns": MessageLookupByLibrary.simpleMessage(
      "Refused: a table holds at most 128 columns.",
    ),
    "tableRefusedName": MessageLookupByLibrary.simpleMessage(
      "Refused: a column name has 1 to 256 bytes.",
    ),
    "tableRefusedNameTaken": MessageLookupByLibrary.simpleMessage(
      "Refused: the table already has a column with this name.",
    ),
    "tableRefusedRows": MessageLookupByLibrary.simpleMessage(
      "Refused: a table holds at most 10 000 rows.",
    ),
    "tableRemoveColumn": MessageLookupByLibrary.simpleMessage("Remove column"),
    "tableRemoveRow": MessageLookupByLibrary.simpleMessage("Remove row"),
    "tableRenameColumn": MessageLookupByLibrary.simpleMessage("Rename column"),
    "tagActiveStandby": MessageLookupByLibrary.simpleMessage(
      "active + standby",
    ),
    "tagDownstreamOf": m565,
    "tagNeeds": m566,
    "tagNew": MessageLookupByLibrary.simpleMessage("new"),
    "tagPlainHttp": MessageLookupByLibrary.simpleMessage("plain http"),
    "tagRunsNow": MessageLookupByLibrary.simpleMessage("runs now"),
    "tagStaged": MessageLookupByLibrary.simpleMessage("staged"),
    "tagUsedBefore": MessageLookupByLibrary.simpleMessage("used before"),
    "taskAwaiting": MessageLookupByLibrary.simpleMessage("awaiting approval"),
    "taskAwaitingAnswer": MessageLookupByLibrary.simpleMessage(
      "awaiting your answer",
    ),
    "taskBy": m567,
    "taskDone": MessageLookupByLibrary.simpleMessage("done"),
    "taskFailed": MessageLookupByLibrary.simpleMessage("failed or stopped"),
    "taskFailedAt": m568,
    "taskListNote": m569,
    "taskNoChanges": MessageLookupByLibrary.simpleMessage("nothing changed"),
    "taskPlanning": MessageLookupByLibrary.simpleMessage("planning"),
    "taskReplaced": m570,
    "taskRunning": MessageLookupByLibrary.simpleMessage("running"),
    "thisBroker": MessageLookupByLibrary.simpleMessage("this broker"),
    "thisNetwork": MessageLookupByLibrary.simpleMessage("this network"),
    "timelineAudit": MessageLookupByLibrary.simpleMessage("From sys/audit"),
    "timelineAuditLine": m571,
    "timelineAuditNone": MessageLookupByLibrary.simpleMessage(
      "No changes of this point in the last 500 records of sys/audit.",
    ),
    "timelineLabel": m572,
    "tlsCertificateOf": m573,
    "tlsNotTrusted": m574,
    "tlsPinned": m575,
    "toAccept": MessageLookupByLibrary.simpleMessage("to accept"),
    "toastDismiss": MessageLookupByLibrary.simpleMessage("Dismiss"),
    "toastHidesIn": m576,
    "toastNotifications": MessageLookupByLibrary.simpleMessage("Notifications"),
    "toastStays": m577,
    "toastStream": MessageLookupByLibrary.simpleMessage(
      "Studio reopens the streams when it is back.",
    ),
    "todayUsed": m578,
    "tokenForBelow": MessageLookupByLibrary.simpleMessage(
      "Token for a site below",
    ),
    "tokenHours": MessageLookupByLibrary.simpleMessage("Valid for hours"),
    "tokenNote": MessageLookupByLibrary.simpleMessage(
      "One token admits a broker at once. It is shown once; set its uses and hours.",
    ),
    "tokenUses": MessageLookupByLibrary.simpleMessage("Uses"),
    "trayNoProjects": MessageLookupByLibrary.simpleMessage("No projects yet"),
    "trayOpenStudio": MessageLookupByLibrary.simpleMessage("Open WYRM Studio"),
    "trayProjects": MessageLookupByLibrary.simpleMessage("Projects"),
    "trayQuit": MessageLookupByLibrary.simpleMessage("Quit WYRM Studio"),
    "trayTooltip": MessageLookupByLibrary.simpleMessage("WYRM Studio"),
    "treeAction": MessageLookupByLibrary.simpleMessage("Action"),
    "treeActionNote": MessageLookupByLibrary.simpleMessage(
      "a block that runs it when run when turns true; its arguments are fields.",
    ),
    "treeActionNote2": MessageLookupByLibrary.simpleMessage(
      "a block that runs it: its parameters are fields you fill from other blocks, with a trigger.",
    ),
    "treeDraft": MessageLookupByLibrary.simpleMessage("draft"),
    "treeEmpty": MessageLookupByLibrary.simpleMessage("Nothing to show here."),
    "treeLoading": MessageLookupByLibrary.simpleMessage("Reading the tree…"),
    "treeNoteLead": MessageLookupByLibrary.simpleMessage(
      "The tree shows data only.",
    ),
    "treeNoteMiddle": MessageLookupByLibrary.simpleMessage("is edited in"),
    "treeOf": m579,
    "treePoint": MessageLookupByLibrary.simpleMessage("Point"),
    "treePointNote": MessageLookupByLibrary.simpleMessage(
      "on a block: adds it as a field. On the canvas: a new block of that node.",
    ),
    "treePointNote2": MessageLookupByLibrary.simpleMessage(
      "on the canvas: a block that reads it (a writable point asks Read or Write; Alt writes). On a field: wired into it.",
    ),
    "trendAll": MessageLookupByLibrary.simpleMessage("all"),
    "trendAllHidden": MessageLookupByLibrary.simpleMessage(
      "All series are hidden.",
    ),
    "trendAvg": m580,
    "trendBadRecorded": MessageLookupByLibrary.simpleMessage(
      "bad quality recorded",
    ),
    "trendBucket": m581,
    "trendClearMarker": MessageLookupByLibrary.simpleMessage(
      "Click A again to clear it",
    ),
    "trendDelta": m582,
    "trendDescribe": m583,
    "trendFollowNow": MessageLookupByLibrary.simpleMessage("Follow now"),
    "trendHint": MessageLookupByLibrary.simpleMessage(
      "Hover for values · drag on the chart to zoom · click to set marker A · drag or resize the window below · double-click resets · ← → move the focused handle",
    ),
    "trendHoursMinutes": m584,
    "trendLocked": m585,
    "trendMarker": m586,
    "trendMinMax": m587,
    "trendMinutes": m588,
    "trendMonths": MessageLookupByLibrary.simpleMessage(
      "Jan,Feb,Mar,Apr,May,Jun,Jul,Aug,Sep,Oct,Nov,Dec",
    ),
    "trendMoveWindow": MessageLookupByLibrary.simpleMessage(
      "Drag to move the window",
    ),
    "trendNoData": MessageLookupByLibrary.simpleMessage("no data"),
    "trendNoDataRecorded": MessageLookupByLibrary.simpleMessage(
      "no data recorded",
    ),
    "trendNothing": MessageLookupByLibrary.simpleMessage(
      "No values recorded in this range.",
    ),
    "trendNow": MessageLookupByLibrary.simpleMessage("now"),
    "trendPoint": m589,
    "trendRaw": MessageLookupByLibrary.simpleMessage("raw"),
    "trendRawAt": m590,
    "trendResetZoom": MessageLookupByLibrary.simpleMessage("Reset zoom"),
    "trendSeconds": m591,
    "trendSetMarker": MessageLookupByLibrary.simpleMessage(
      "Click to set marker A",
    ),
    "trendShowHide": m592,
    "trendStepDays": m593,
    "trendStepHours": m594,
    "trendStepMinutes": m595,
    "trendUncertain": MessageLookupByLibrary.simpleMessage(
      "uncertain · stale reads in this bucket",
    ),
    "trendWeekdays": MessageLookupByLibrary.simpleMessage(
      "Mon,Tue,Wed,Thu,Fri,Sat,Sun",
    ),
    "trendWindowEnd": MessageLookupByLibrary.simpleMessage("End of the window"),
    "trendWindowStart": MessageLookupByLibrary.simpleMessage(
      "Start of the window",
    ),
    "triggerBlock": MessageLookupByLibrary.simpleMessage(
      "Trigger block: it acts when a trigger port fires",
    ),
    "triggerFires": MessageLookupByLibrary.simpleMessage(
      "A trigger port. An event fires it, or a value that differs from the one before. A start value, a constant and null never fire it.",
    ),
    "trustCode": MessageLookupByLibrary.simpleMessage("CA code"),
    "trustMatches": m596,
    "trustRefusedChain": m597,
    "trustRefusedChanged": MessageLookupByLibrary.simpleMessage(
      "The gateway now sends another CA than the one shown. Nothing was trusted.",
    ),
    "trustRefusedMismatch": MessageLookupByLibrary.simpleMessage(
      "The code the gateway claims is not the code of its CA. Nothing was trusted.",
    ),
    "trustRefusedNoAnswer": MessageLookupByLibrary.simpleMessage(
      "The gateway did not answer again. Nothing was trusted.",
    ),
    "trustTitle": m598,
    "trustWhere": m599,
    "trustWhy": m600,
    "tryAgain": MessageLookupByLibrary.simpleMessage("Try again"),
    "turnOn": MessageLookupByLibrary.simpleMessage("Turn on"),
    "typeOrFind": MessageLookupByLibrary.simpleMessage(
      "Type the address, or find one on this network.",
    ),
    "unbind": MessageLookupByLibrary.simpleMessage("Unbind"),
    "unitNumber": m601,
    "unlockAgoNow": MessageLookupByLibrary.simpleMessage("now"),
    "unlockAnother": MessageLookupByLibrary.simpleMessage(
      "Another account or gateway",
    ),
    "unlockCancelTitle": m602,
    "unlockChangedFaces": m603,
    "unlockChangedFingers": m604,
    "unlockChangedTitle": m605,
    "unlockChecking": m606,
    "unlockConfirmPrompt": m607,
    "unlockDeviceComputer": MessageLookupByLibrary.simpleMessage(
      "this computer",
    ),
    "unlockDeviceIphone": MessageLookupByLibrary.simpleMessage("this iPhone"),
    "unlockDeviceMac": MessageLookupByLibrary.simpleMessage("this Mac"),
    "unlockDevicePc": MessageLookupByLibrary.simpleMessage("this PC"),
    "unlockDevicePhone": MessageLookupByLibrary.simpleMessage("this phone"),
    "unlockDontAsk": MessageLookupByLibrary.simpleMessage(
      "Don’t ask on this computer",
    ),
    "unlockDueCompanyDaysTitle": m608,
    "unlockDueCompanyTitle": m609,
    "unlockDueDirDaysNext": m610,
    "unlockDueDirNext": m611,
    "unlockDuePlainText": m612,
    "unlockDuePlainTitle": m613,
    "unlockDueSsoDaysNext": m614,
    "unlockDueSsoNext": m615,
    "unlockDueText": m616,
    "unlockDueTitle": m617,
    "unlockEnablePrompt": m618,
    "unlockFactEndsFaces": MessageLookupByLibrary.simpleMessage(
      "It ends when the faces here change, when your password changes, or when an administrator removes this device.",
    ),
    "unlockFactEndsFingers": MessageLookupByLibrary.simpleMessage(
      "It ends when the fingerprints here change, when your password changes, or when an administrator removes this device.",
    ),
    "unlockFactFresh": m619,
    "unlockFactPassword": m620,
    "unlockFactSignIn": m621,
    "unlockFactSignInNoDays": m622,
    "unlockFactSite": m623,
    "unlockFactStandby": m624,
    "unlockFactStore": m625,
    "unlockFallbackSso": m626,
    "unlockFallbackText": m627,
    "unlockKeyIn": m628,
    "unlockLastPassword": MessageLookupByLibrary.simpleMessage("password"),
    "unlockLastUsed": m629,
    "unlockLockoutTitle": m630,
    "unlockLogInTo": m631,
    "unlockNameBiometric": MessageLookupByLibrary.simpleMessage("biometrics"),
    "unlockNameFace": MessageLookupByLibrary.simpleMessage("face unlock"),
    "unlockNameFingerprint": MessageLookupByLibrary.simpleMessage(
      "fingerprint",
    ),
    "unlockNameIris": MessageLookupByLibrary.simpleMessage("iris"),
    "unlockNoBioFactOther": MessageLookupByLibrary.simpleMessage(
      "On a computer with a fingerprint reader, use macOS or Windows to unlock with it.",
    ),
    "unlockNoBioFactRemember": MessageLookupByLibrary.simpleMessage(
      "Studio remembers the gateway and the user, never the password.",
    ),
    "unlockNoBioText": MessageLookupByLibrary.simpleMessage(
      "Studio can only bind a key to Touch ID, Face ID, Windows Hello or an Android fingerprint. Here it will ask for the password each time.",
    ),
    "unlockNoBioTitle": MessageLookupByLibrary.simpleMessage(
      "This computer has no biometric unlock",
    ),
    "unlockNoneLinux": MessageLookupByLibrary.simpleMessage(
      "Linux has no system prompt Studio can bind a key to, so this computer always asks for the password.",
    ),
    "unlockNoneOther": MessageLookupByLibrary.simpleMessage(
      "Studio found no Touch ID or Windows Hello set up here, so this computer asks for the password.",
    ),
    "unlockNoneTitle": MessageLookupByLibrary.simpleMessage(
      "No biometric unlock on this computer",
    ),
    "unlockNotNow": MessageLookupByLibrary.simpleMessage("Not now"),
    "unlockOffSso": m632,
    "unlockOffText": MessageLookupByLibrary.simpleMessage(
      "An administrator turned devices off on this gateway. Studio removed its key; log in with the password.",
    ),
    "unlockOffTitle": m633,
    "unlockOffToast": m634,
    "unlockOfferChecked": m635,
    "unlockOfferText": m636,
    "unlockOfferTitle": m637,
    "unlockOpenStudio": MessageLookupByLibrary.simpleMessage("Open Studio"),
    "unlockOrEnter": MessageLookupByLibrary.simpleMessage("Or press Enter"),
    "unlockPasswordChangedText": MessageLookupByLibrary.simpleMessage(
      "A new password signs out every device. Log in with the new one.",
    ),
    "unlockPasswordChangedTitle": MessageLookupByLibrary.simpleMessage(
      "Your password changed",
    ),
    "unlockPasswordFor": m638,
    "unlockPlusStandby": m639,
    "unlockPolicyLine": m640,
    "unlockPrompt": m641,
    "unlockReEnable": m642,
    "unlockRemovedSso": m643,
    "unlockRemovedText": m644,
    "unlockRemovedTitle": MessageLookupByLibrary.simpleMessage(
      "Removed by an administrator",
    ),
    "unlockRoleOn": m645,
    "unlockStoreAndroid": MessageLookupByLibrary.simpleMessage(
      "this phone’s hardware keystore",
    ),
    "unlockStoreIos": MessageLookupByLibrary.simpleMessage(
      "this iPhone’s Secure Enclave",
    ),
    "unlockStoreMac": MessageLookupByLibrary.simpleMessage(
      "this Mac’s Secure Enclave",
    ),
    "unlockStoreWindows": MessageLookupByLibrary.simpleMessage("this PC’s TPM"),
    "unlockToOpen": m646,
    "unlockUnknownSso": m647,
    "unlockUnknownText": m648,
    "unlockUnknownTitle": m649,
    "unlockUse": m650,
    "unlockUsePassword": MessageLookupByLibrary.simpleMessage(
      "Use the password",
    ),
    "unlockUseSso": m651,
    "unlockVia": m652,
    "unlockViaOnly": m653,
    "unlockWelcomeBack": MessageLookupByLibrary.simpleMessage("Welcome back"),
    "unlockWith": m654,
    "unpinField": MessageLookupByLibrary.simpleMessage("Unpin from block"),
    "unreachableAdvice": MessageLookupByLibrary.simpleMessage(
      "The broker may be restarting or this computer is on another network.",
    ),
    "unsubscribeNote": MessageLookupByLibrary.simpleMessage(
      "The point stops being recorded; its rows stay.",
    ),
    "upFor": m655,
    "updAllOfficial": MessageLookupByLibrary.simpleMessage(
      "Update all official…",
    ),
    "updAsksMore": MessageLookupByLibrary.simpleMessage(
      "It asks for more rights",
    ),
    "updAuditRollback": MessageLookupByLibrary.simpleMessage(
      "Audit: update_rollback",
    ),
    "updAuditUpdate": MessageLookupByLibrary.simpleMessage(
      "Audit: package_update, restore_point",
    ),
    "updBefore": MessageLookupByLibrary.simpleMessage("Before it starts"),
    "updChecking": MessageLookupByLibrary.simpleMessage("health check"),
    "updChooseArchive": MessageLookupByLibrary.simpleMessage(
      "Choose the archive…",
    ),
    "updClose": MessageLookupByLibrary.simpleMessage("Close"),
    "updColPackage": MessageLookupByLibrary.simpleMessage("Package"),
    "updColVersion": MessageLookupByLibrary.simpleMessage("Version"),
    "updCustom": MessageLookupByLibrary.simpleMessage("custom"),
    "updDo": m656,
    "updFailed": m657,
    "updFailedNote": MessageLookupByLibrary.simpleMessage(
      "The health check ended without an answer from every link.",
    ),
    "updFromFile": MessageLookupByLibrary.simpleMessage("A newer archive"),
    "updFromFileNote": m658,
    "updFromFileRow": MessageLookupByLibrary.simpleMessage("Update from file…"),
    "updGoneTile": MessageLookupByLibrary.simpleMessage("gone"),
    "updHotStart": m659,
    "updHotStartNote": MessageLookupByLibrary.simpleMessage(
      "The running app gets the new code in place.",
    ),
    "updKept": MessageLookupByLibrary.simpleMessage(
      "Settings and nodes are kept",
    ),
    "updKeptNote": MessageLookupByLibrary.simpleMessage(
      "Each link keeps its private data; the new version reads it.",
    ),
    "updKeptTile": MessageLookupByLibrary.simpleMessage("kept"),
    "updKeptUntil": m660,
    "updLeave": MessageLookupByLibrary.simpleMessage(
      "You can leave this screen; it goes on.",
    ),
    "updLinksCount": m661,
    "updLinksRestart": m662,
    "updLinksRestartNote": MessageLookupByLibrary.simpleMessage(
      "Their values pause while each restarts; their nodes are declared again from the settings they keep.",
    ),
    "updNeedsConfig": MessageLookupByLibrary.simpleMessage(
      "Needs config on sys/links",
    ),
    "updNeverUpdated": MessageLookupByLibrary.simpleMessage(
      "This package was not updated on this broker yet.",
    ),
    "updNewTile": MessageLookupByLibrary.simpleMessage("new"),
    "updNoNotes": MessageLookupByLibrary.simpleMessage(
      "The repository gives no notes for this version.",
    ),
    "updNoPoints": MessageLookupByLibrary.simpleMessage(
      "No restore point is kept for its links.",
    ),
    "updNodes": MessageLookupByLibrary.simpleMessage("Nodes before and after"),
    "updNothing": MessageLookupByLibrary.simpleMessage(
      "Every package is up to date.",
    ),
    "updOfficial": MessageLookupByLibrary.simpleMessage("official"),
    "updOpenLink": m663,
    "updOpenLog": MessageLookupByLibrary.simpleMessage("Open the log"),
    "updOptAccept": MessageLookupByLibrary.simpleMessage(
      "Accept the new rights it asks for",
    ),
    "updOptAuto": MessageLookupByLibrary.simpleMessage(
      "Roll back by itself if a link does not come back with all its nodes in 2 min",
    ),
    "updOptPoint": MessageLookupByLibrary.simpleMessage(
      "Save a restore point of each link (settings, secrets, private data)",
    ),
    "updOptPointLocked": MessageLookupByLibrary.simpleMessage(
      "The store format changes: a rollback needs the restore point",
    ),
    "updPillDone": MessageLookupByLibrary.simpleMessage("done"),
    "updPillFailed": MessageLookupByLibrary.simpleMessage("failed"),
    "updPillRolledBack": MessageLookupByLibrary.simpleMessage("rolled back"),
    "updPillUnknown": MessageLookupByLibrary.simpleMessage("unknown"),
    "updPointBeforeRestore": m664,
    "updPointBeforeUpdate": m665,
    "updPoints": MessageLookupByLibrary.simpleMessage("Restore points"),
    "updRights": MessageLookupByLibrary.simpleMessage("Rights and network"),
    "updRightsNote": MessageLookupByLibrary.simpleMessage(
      "If the new version asks for more than the links have, the broker installs nothing and lists them here for you to accept.",
    ),
    "updRollBack": MessageLookupByLibrary.simpleMessage("Roll back"),
    "updRollBackNote": m666,
    "updRollBackTitle": m667,
    "updRollBackTo": m668,
    "updRolledBackNote": MessageLookupByLibrary.simpleMessage(
      "The links run the kept version again.",
    ),
    "updRolledBackTo": m669,
    "updRowChecking": MessageLookupByLibrary.simpleMessage("being checked"),
    "updRuns": m670,
    "updRunsNote": m671,
    "updStateChanges": m672,
    "updStateChangesNote": MessageLookupByLibrary.simpleMessage(
      "The old version cannot read the new store: a rollback restores the store of the restore point.",
    ),
    "updStateCustom": MessageLookupByLibrary.simpleMessage(
      "Store format: the archive says",
    ),
    "updStateCustomNote": MessageLookupByLibrary.simpleMessage(
      "If the archive does not read the installed store format, the broker refuses an update without a restore point.",
    ),
    "updStateSame": m673,
    "updStateSameNote": MessageLookupByLibrary.simpleMessage(
      "The new version reads the store of the installed one.",
    ),
    "updStepNodes": MessageLookupByLibrary.simpleMessage(
      "Health: every link back with its nodes",
    ),
    "updStepNodesCount": m674,
    "updStepPackage": MessageLookupByLibrary.simpleMessage(
      "Package fetched, checked and unpacked beside the old version",
    ),
    "updStepPoint": MessageLookupByLibrary.simpleMessage(
      "Restore points saved",
    ),
    "updStepPointSaved": MessageLookupByLibrary.simpleMessage(
      "one for each link",
    ),
    "updStepRestart": MessageLookupByLibrary.simpleMessage("Links restarted"),
    "updStopAndRollBack": MessageLookupByLibrary.simpleMessage(
      "Stop and roll back",
    ),
    "updSubCustom": m675,
    "updSubOfficial": m676,
    "updTab": MessageLookupByLibrary.simpleMessage("Updates"),
    "updTabNote": MessageLookupByLibrary.simpleMessage(
      "Links whose package has a newer version. Every link of a package is updated together, and the broker keeps what it needs to go back.",
    ),
    "updThen": MessageLookupByLibrary.simpleMessage("Then"),
    "updTitle": m677,
    "updTitleCustom": m678,
    "updTitleDone": m679,
    "updTitleRolledBack": m680,
    "updTogether": MessageLookupByLibrary.simpleMessage("updated together"),
    "updUnknownResult": m681,
    "updUnknownResultNote": MessageLookupByLibrary.simpleMessage(
      "Studio does not know this result. The broker\'s log says more.",
    ),
    "updUpdating": m682,
    "updUpdatingButton": MessageLookupByLibrary.simpleMessage("Updating…"),
    "updUpdatingSub": MessageLookupByLibrary.simpleMessage(
      "Values of its links pause while each restarts.",
    ),
    "updVersionsOf": m683,
    "updWhatChanges": MessageLookupByLibrary.simpleMessage(
      "What changes for the broker",
    ),
    "updWhatIsNew": m684,
    "updWorking": MessageLookupByLibrary.simpleMessage("installing"),
    "updating": MessageLookupByLibrary.simpleMessage("Updating…"),
    "upstream": MessageLookupByLibrary.simpleMessage("upstream"),
    "upstreamBroker": MessageLookupByLibrary.simpleMessage("Upstream broker"),
    "upstreamConfigOff": m685,
    "upstreamFooter": MessageLookupByLibrary.simpleMessage(
      "An upstream configured in wyrmd.json5 is changed there; one added here is removed with sys/upstream/<name> ▸ Remove.",
    ),
    "useStandby": MessageLookupByLibrary.simpleMessage("Use the standby"),
    "user": MessageLookupByLibrary.simpleMessage("User"),
    "userActive": MessageLookupByLibrary.simpleMessage("Active"),
    "userDisabled": MessageLookupByLibrary.simpleMessage("Disabled"),
    "userRolesByHand": MessageLookupByLibrary.simpleMessage("Roles by hand"),
    "userRolesByHandNote": m686,
    "userSourceLocal": MessageLookupByLibrary.simpleMessage("local"),
    "validate": MessageLookupByLibrary.simpleMessage("Validate"),
    "valueCopied": MessageLookupByLibrary.simpleMessage("Value copied"),
    "valuesDeployed": MessageLookupByLibrary.simpleMessage(
      "the deployed version",
    ),
    "valuesPreview": MessageLookupByLibrary.simpleMessage(
      "a preview of the draft; nothing is written",
    ),
    "versionDeployed": m687,
    "viaSite": m688,
    "viewEdActAction": MessageLookupByLibrary.simpleMessage("Action"),
    "viewEdActAsk": MessageLookupByLibrary.simpleMessage("Ask first"),
    "viewEdActAskNote": MessageLookupByLibrary.simpleMessage(
      "Empty: no question. A write to a device should ask.",
    ),
    "viewEdActEnabled": MessageLookupByLibrary.simpleMessage("Enabled when"),
    "viewEdActEquals": MessageLookupByLibrary.simpleMessage("equals"),
    "viewEdActInvoke": MessageLookupByLibrary.simpleMessage("Run an action"),
    "viewEdActKey": MessageLookupByLibrary.simpleMessage("Key"),
    "viewEdActNode": MessageLookupByLibrary.simpleMessage("Node"),
    "viewEdActNone": MessageLookupByLibrary.simpleMessage("Nothing"),
    "viewEdActNote": MessageLookupByLibrary.simpleMessage(
      "It runs with the rights of whoever presses it, never yours. \$value is the control\'s own new value.",
    ),
    "viewEdActOpen": MessageLookupByLibrary.simpleMessage("Open a page"),
    "viewEdActPage": MessageLookupByLibrary.simpleMessage("Page"),
    "viewEdActSet": MessageLookupByLibrary.simpleMessage("Set a value"),
    "viewEdActValue": MessageLookupByLibrary.simpleMessage("Value"),
    "viewEdAdd": MessageLookupByLibrary.simpleMessage("Add"),
    "viewEdAddMimic": MessageLookupByLibrary.simpleMessage("+ Mimic page"),
    "viewEdAddPage": MessageLookupByLibrary.simpleMessage("+ Page"),
    "viewEdAddRule": MessageLookupByLibrary.simpleMessage("+ Rule"),
    "viewEdAuto": MessageLookupByLibrary.simpleMessage("auto"),
    "viewEdBind": MessageLookupByLibrary.simpleMessage("Bind…"),
    "viewEdBindHint": MessageLookupByLibrary.simpleMessage(
      "A key (wy/…) binds a value to live data; anything else is the value itself.",
    ),
    "viewEdBoxNote": MessageLookupByLibrary.simpleMessage(
      "In the sheet\'s own units, from its top left corner. A part later in Layers is drawn over an earlier one.",
    ),
    "viewEdBoxNotePercent": MessageLookupByLibrary.simpleMessage(
      "In percent of the stack\'s area, from its top left corner. A part later in Layers is drawn over an earlier one.",
    ),
    "viewEdBoxX": MessageLookupByLibrary.simpleMessage("X"),
    "viewEdBoxY": MessageLookupByLibrary.simpleMessage("Y"),
    "viewEdCmpAbove": MessageLookupByLibrary.simpleMessage("is above"),
    "viewEdCmpBelow": MessageLookupByLibrary.simpleMessage("is below"),
    "viewEdCmpEquals": MessageLookupByLibrary.simpleMessage("equals"),
    "viewEdCmpNot": MessageLookupByLibrary.simpleMessage("is not"),
    "viewEdCols": m689,
    "viewEdDesktop": MessageLookupByLibrary.simpleMessage("Desktop"),
    "viewEdEarlier": MessageLookupByLibrary.simpleMessage("Earlier"),
    "viewEdElements": MessageLookupByLibrary.simpleMessage("Elements"),
    "viewEdElementsNote": MessageLookupByLibrary.simpleMessage(
      "A new element goes into the picked container, or onto the page.",
    ),
    "viewEdGroupControl": MessageLookupByLibrary.simpleMessage("Control"),
    "viewEdGroupLayout": MessageLookupByLibrary.simpleMessage("Layout"),
    "viewEdGroupName": MessageLookupByLibrary.simpleMessage("Group name"),
    "viewEdGroupShow": MessageLookupByLibrary.simpleMessage("Show"),
    "viewEdHeight": MessageLookupByLibrary.simpleMessage("Height"),
    "viewEdLater": MessageLookupByLibrary.simpleMessage("Later"),
    "viewEdLayers": MessageLookupByLibrary.simpleMessage("Layers"),
    "viewEdLayersNote": MessageLookupByLibrary.simpleMessage(
      "Order here is the drawing order.",
    ),
    "viewEdMenu": MessageLookupByLibrary.simpleMessage("Menu"),
    "viewEdMenuAddGroup": MessageLookupByLibrary.simpleMessage("+ Group"),
    "viewEdMenuAddPage": MessageLookupByLibrary.simpleMessage("+ This page"),
    "viewEdMenuEach": m690,
    "viewEdMenuEachOff": MessageLookupByLibrary.simpleMessage("One item only"),
    "viewEdMenuEmpty": MessageLookupByLibrary.simpleMessage(
      "The menu is empty.",
    ),
    "viewEdMenuGroup": MessageLookupByLibrary.simpleMessage("group"),
    "viewEdMenuGroupList": MessageLookupByLibrary.simpleMessage(
      "List its pages",
    ),
    "viewEdMenuNest": MessageLookupByLibrary.simpleMessage(
      "Into the group above",
    ),
    "viewEdMenuNote": MessageLookupByLibrary.simpleMessage(
      "The project\'s menu: pages, groups of pages, or one item per child of a node. A page not in the menu is still opened by a button or a card.",
    ),
    "viewEdMenuPerChild": m691,
    "viewEdMenuUnnest": MessageLookupByLibrary.simpleMessage(
      "Out of its group",
    ),
    "viewEdNewGroupNote": MessageLookupByLibrary.simpleMessage(
      "A group of the menu holds pages.",
    ),
    "viewEdNewGroupTitle": MessageLookupByLibrary.simpleMessage("New group"),
    "viewEdNewMimicNote": MessageLookupByLibrary.simpleMessage(
      "A mimic page: a sheet of a fixed size, its parts placed freely.",
    ),
    "viewEdNewPageNote": MessageLookupByLibrary.simpleMessage(
      "A dashboard page: a grid of 12 columns.",
    ),
    "viewEdNewPageTitle": MessageLookupByLibrary.simpleMessage("New page"),
    "viewEdNoDraft": MessageLookupByLibrary.simpleMessage(
      "This page\'s document does not read as a page. Open it in the views lab.",
    ),
    "viewEdNothingPicked": MessageLookupByLibrary.simpleMessage(
      "Pick an element on the page, or add one from Elements.",
    ),
    "viewEdOnPress": MessageLookupByLibrary.simpleMessage("On press"),
    "viewEdOrder": MessageLookupByLibrary.simpleMessage("Order"),
    "viewEdPageElements": m692,
    "viewEdPageFree": MessageLookupByLibrary.simpleMessage("free"),
    "viewEdPageGrid": MessageLookupByLibrary.simpleMessage("grid"),
    "viewEdPageHome": MessageLookupByLibrary.simpleMessage("the first page"),
    "viewEdPageName": MessageLookupByLibrary.simpleMessage("Page name"),
    "viewEdPageParam": m693,
    "viewEdPages": MessageLookupByLibrary.simpleMessage("Pages"),
    "viewEdPagesNote": MessageLookupByLibrary.simpleMessage(
      "A page with a variable is one layout opened for many things: its keys are written relative to it.",
    ),
    "viewEdPhone": MessageLookupByLibrary.simpleMessage("Phone"),
    "viewEdPlace": MessageLookupByLibrary.simpleMessage("Place on the grid"),
    "viewEdPlaceCanvas": MessageLookupByLibrary.simpleMessage(
      "Place on the canvas",
    ),
    "viewEdPlaceStack": MessageLookupByLibrary.simpleMessage(
      "Place in the stack",
    ),
    "viewEdPreview": MessageLookupByLibrary.simpleMessage("Preview"),
    "viewEdProperties": MessageLookupByLibrary.simpleMessage("Properties"),
    "viewEdPublish": MessageLookupByLibrary.simpleMessage("Publish"),
    "viewEdRedo": MessageLookupByLibrary.simpleMessage("Redo"),
    "viewEdRemove": MessageLookupByLibrary.simpleMessage("Remove element"),
    "viewEdRemoveRule": MessageLookupByLibrary.simpleMessage("Remove rule"),
    "viewEdRows": m694,
    "viewEdRuleWhen": m695,
    "viewEdRules": MessageLookupByLibrary.simpleMessage("Rules"),
    "viewEdRulesNote": MessageLookupByLibrary.simpleMessage(
      "The first rule that holds gives the state; with none, the part\'s own. A state is a role: the style guide colours it.",
    ),
    "viewEdShowNote": MessageLookupByLibrary.simpleMessage(
      "Empty: always shown. A key, then how its value is compared.",
    ),
    "viewEdShowWhen": MessageLookupByLibrary.simpleMessage("Show when"),
    "viewEdStateAlarm": MessageLookupByLibrary.simpleMessage("Alarm"),
    "viewEdStateNormal": MessageLookupByLibrary.simpleMessage("Normal"),
    "viewEdStateOff": MessageLookupByLibrary.simpleMessage("Off"),
    "viewEdStateOn": MessageLookupByLibrary.simpleMessage("On"),
    "viewEdStateRules": MessageLookupByLibrary.simpleMessage("State by rule"),
    "viewEdStateWarn": MessageLookupByLibrary.simpleMessage("Warning"),
    "viewEdTablet": MessageLookupByLibrary.simpleMessage("Tablet"),
    "viewEdUndo": MessageLookupByLibrary.simpleMessage("Undo"),
    "viewEdWidth": MessageLookupByLibrary.simpleMessage("Width"),
    "viewPartTipAlarmList": MessageLookupByLibrary.simpleMessage(
      "The alarm list of the alarm link",
    ),
    "viewPartTipButton": MessageLookupByLibrary.simpleMessage(
      "Runs an action, sets a value or opens a page",
    ),
    "viewPartTipCanvas": MessageLookupByLibrary.simpleMessage(
      "A sheet of a fixed size: parts placed freely",
    ),
    "viewPartTipCard": MessageLookupByLibrary.simpleMessage(
      "A container with a title",
    ),
    "viewPartTipColumn": MessageLookupByLibrary.simpleMessage(
      "Its parts one under another",
    ),
    "viewPartTipGrid": MessageLookupByLibrary.simpleMessage(
      "A grid of 12 columns",
    ),
    "viewPartTipImage": MessageLookupByLibrary.simpleMessage(
      "A picture from an address, kept in a cache",
    ),
    "viewPartTipLamp": MessageLookupByLibrary.simpleMessage(
      "On/off or a state by colour",
    ),
    "viewPartTipPipe": MessageLookupByLibrary.simpleMessage(
      "A pipe of a mimic: straight or a bend, coloured while it flows",
    ),
    "viewPartTipRow": MessageLookupByLibrary.simpleMessage(
      "Its parts side by side",
    ),
    "viewPartTipShape": MessageLookupByLibrary.simpleMessage(
      "An outline of a mimic: a vessel, a room, a zone",
    ),
    "viewPartTipSlider": MessageLookupByLibrary.simpleMessage(
      "Writes a number in a range",
    ),
    "viewPartTipStack": MessageLookupByLibrary.simpleMessage(
      "Parts one over another, placed in percent of its area",
    ),
    "viewPartTipSwitch": MessageLookupByLibrary.simpleMessage(
      "Writes true or false",
    ),
    "viewPartTipSymbol": MessageLookupByLibrary.simpleMessage(
      "A pump, a valve, a motor, a fan or a tank: running, fault, level",
    ),
    "viewPartTipText": MessageLookupByLibrary.simpleMessage(
      "A heading or a note",
    ),
    "viewPartTipTrend": MessageLookupByLibrary.simpleMessage(
      "Live and history lines",
    ),
    "viewPartTipValue": MessageLookupByLibrary.simpleMessage(
      "A number or text with its unit",
    ),
    "viewRunDraft": MessageLookupByLibrary.simpleMessage("draft"),
    "viewRunFullScreen": MessageLookupByLibrary.simpleMessage("Full screen"),
    "viewRunLive": m696,
    "viewValue": MessageLookupByLibrary.simpleMessage("View value"),
    "viewerBadBool": MessageLookupByLibrary.simpleMessage("true or false"),
    "viewerBadJson": MessageLookupByLibrary.simpleMessage(
      "Not a JSON map or list",
    ),
    "viewerBadNumber": MessageLookupByLibrary.simpleMessage("Not a number"),
    "viewerCopyCsv": MessageLookupByLibrary.simpleMessage("Copy CSV"),
    "viewerCopyJson": MessageLookupByLibrary.simpleMessage("Copy JSON"),
    "viewerCsvHeaderOff": MessageLookupByLibrary.simpleMessage("no header row"),
    "viewerCsvHeaderOn": MessageLookupByLibrary.simpleMessage(
      "the first row names the columns",
    ),
    "viewerCsvRefused": MessageLookupByLibrary.simpleMessage(
      "The block refuses this text (parse_error): it has no row, or it passes a bound of a table.",
    ),
    "viewerCsvRules": m697,
    "viewerCsvWired": MessageLookupByLibrary.simpleMessage(
      "A wire feeds the delimiter or the header: the table uses the values they hold now.",
    ),
    "viewerDiscard": MessageLookupByLibrary.simpleMessage("Discard"),
    "viewerEdit": MessageLookupByLibrary.simpleMessage("Edit"),
    "viewerEditJson": MessageLookupByLibrary.simpleMessage("Edit as JSON"),
    "viewerEmpty": MessageLookupByLibrary.simpleMessage(
      "Empty: the field goes back to its default",
    ),
    "viewerLockedBound": MessageLookupByLibrary.simpleMessage(
      "Read only: a wire feeds this field. Unbind it to type a value.",
    ),
    "viewerLockedInput": MessageLookupByLibrary.simpleMessage(
      "Read only: this input holds no typed value. Bind an output to it.",
    ),
    "viewerLockedOutput": MessageLookupByLibrary.simpleMessage(
      "Read only: the block computes this output.",
    ),
    "viewerNotAvailable": MessageLookupByLibrary.simpleMessage(
      "This view is not available",
    ),
    "viewerSave": MessageLookupByLibrary.simpleMessage("Save"),
    "viewerSaveHint": m698,
    "viewerTabTable": MessageLookupByLibrary.simpleMessage("As table"),
    "viewerTabText": MessageLookupByLibrary.simpleMessage("Text"),
    "viewerTableHint": m699,
    "viewsAcknowledge": MessageLookupByLibrary.simpleMessage("Acknowledge"),
    "viewsActCopyLink": MessageLookupByLibrary.simpleMessage("Copy link"),
    "viewsActCopyLinkNote": MessageLookupByLibrary.simpleMessage(
      "The address of this view for a browser.",
    ),
    "viewsActCopyLinkNothing": MessageLookupByLibrary.simpleMessage(
      "Share views and publish the project first.",
    ),
    "viewsActDetails": MessageLookupByLibrary.simpleMessage("Details…"),
    "viewsActDetailsNote": MessageLookupByLibrary.simpleMessage(
      "Name, tags, description and what the view may do.",
    ),
    "viewsActEdit": MessageLookupByLibrary.simpleMessage("Edit"),
    "viewsActEditNote": MessageLookupByLibrary.simpleMessage(
      "Opens the draft; viewers keep the published version.",
    ),
    "viewsActOpen": MessageLookupByLibrary.simpleMessage("Open"),
    "viewsActOpenBrowser": MessageLookupByLibrary.simpleMessage(
      "Open in browser",
    ),
    "viewsActOpenBrowserNote": MessageLookupByLibrary.simpleMessage(
      "Opens this view in the browser of this computer with your session. Nobody logs in again; the link works once, for a minute.",
    ),
    "viewsActOpenNote": MessageLookupByLibrary.simpleMessage(
      "In a window of its own, on live values.",
    ),
    "viewsActPublish": MessageLookupByLibrary.simpleMessage("Publish"),
    "viewsActPublishNote": MessageLookupByLibrary.simpleMessage(
      "The draft becomes the next version.",
    ),
    "viewsActPublishNothing": MessageLookupByLibrary.simpleMessage(
      "The draft is the published version.",
    ),
    "viewsActRemove": MessageLookupByLibrary.simpleMessage("Remove…"),
    "viewsActRemoveNote": MessageLookupByLibrary.simpleMessage(
      "The draft and every version leave this computer.",
    ),
    "viewsActShare": MessageLookupByLibrary.simpleMessage("Share views"),
    "viewsActShareNetwork": MessageLookupByLibrary.simpleMessage(
      "Open to the network",
    ),
    "viewsActShareNetworkNote": MessageLookupByLibrary.simpleMessage(
      "Experimental. Now only a browser on this computer opens the views. Open them to other computers over HTTPS: they log in through this computer, and their browsers warn about Studio\'s own certificate.",
    ),
    "viewsActShareNetworkOn": m700,
    "viewsActShareNetworkStop": MessageLookupByLibrary.simpleMessage(
      "This computer only",
    ),
    "viewsActShareNetworkWaits": MessageLookupByLibrary.simpleMessage(
      "On. Other computers open the views over HTTPS once they are shared.",
    ),
    "viewsActShareNote": MessageLookupByLibrary.simpleMessage(
      "Published views open in a browser on this computer. Each viewer logs in as themselves.",
    ),
    "viewsActShareOn": m701,
    "viewsActSharePort": MessageLookupByLibrary.simpleMessage(
      "Change the port…",
    ),
    "viewsActSharePortNote": m702,
    "viewsActShareStop": MessageLookupByLibrary.simpleMessage(
      "Stop sharing views",
    ),
    "viewsActShareWaits": MessageLookupByLibrary.simpleMessage(
      "On. The views are served once you are logged in to a gateway.",
    ),
    "viewsActUnpublish": MessageLookupByLibrary.simpleMessage("Unpublish"),
    "viewsActUnpublishNote": MessageLookupByLibrary.simpleMessage(
      "Viewers and kiosks stop opening it; the versions stay.",
    ),
    "viewsActUnpublishNothing": MessageLookupByLibrary.simpleMessage(
      "It is not published.",
    ),
    "viewsActionRunning": MessageLookupByLibrary.simpleMessage(
      "Running the action…",
    ),
    "viewsAdminsOnly": m703,
    "viewsAlarmsActive": m704,
    "viewsAlarmsNone": MessageLookupByLibrary.simpleMessage("No active alarms"),
    "viewsBack": MessageLookupByLibrary.simpleMessage("Back"),
    "viewsBadQuality": MessageLookupByLibrary.simpleMessage("bad quality"),
    "viewsCancel": MessageLookupByLibrary.simpleMessage("Cancel"),
    "viewsChangedBy": m705,
    "viewsClosed": MessageLookupByLibrary.simpleMessage("closed"),
    "viewsColChanged": MessageLookupByLibrary.simpleMessage("Changed"),
    "viewsColPages": MessageLookupByLibrary.simpleMessage("Pages"),
    "viewsColState": MessageLookupByLibrary.simpleMessage("State"),
    "viewsColView": MessageLookupByLibrary.simpleMessage("View"),
    "viewsConfirmRun": m706,
    "viewsConfirmRunTitle": MessageLookupByLibrary.simpleMessage(
      "Run this action?",
    ),
    "viewsConfirmSet": m707,
    "viewsConfirmSetTitle": MessageLookupByLibrary.simpleMessage(
      "Write this value?",
    ),
    "viewsCreate": MessageLookupByLibrary.simpleMessage("Create"),
    "viewsDensity": MessageLookupByLibrary.simpleMessage("Density"),
    "viewsDensityAuto": MessageLookupByLibrary.simpleMessage("By width"),
    "viewsDensityKiosk": MessageLookupByLibrary.simpleMessage("Kiosk"),
    "viewsDensityPanel": MessageLookupByLibrary.simpleMessage("Panel"),
    "viewsDetailsTitle": MessageLookupByLibrary.simpleMessage("View details"),
    "viewsDraftChanged": m708,
    "viewsEmpty": MessageLookupByLibrary.simpleMessage(
      "The document draws nothing.",
    ),
    "viewsEveryone": MessageLookupByLibrary.simpleMessage(
      "everyone who logs in",
    ),
    "viewsEyebrow": MessageLookupByLibrary.simpleMessage("View"),
    "viewsFactChanged": MessageLookupByLibrary.simpleMessage("Changed"),
    "viewsFactLink": MessageLookupByLibrary.simpleMessage("Link"),
    "viewsFactOpens": MessageLookupByLibrary.simpleMessage("Who may open"),
    "viewsFactPages": MessageLookupByLibrary.simpleMessage("Pages"),
    "viewsFactStyle": MessageLookupByLibrary.simpleMessage("Style guide"),
    "viewsFactTags": MessageLookupByLibrary.simpleMessage("Tags"),
    "viewsFactVersions": MessageLookupByLibrary.simpleMessage("Versions"),
    "viewsFactWrites": MessageLookupByLibrary.simpleMessage("Sets values"),
    "viewsFault": MessageLookupByLibrary.simpleMessage("fault"),
    "viewsFilterAll": MessageLookupByLibrary.simpleMessage("All"),
    "viewsFilterDrafts": MessageLookupByLibrary.simpleMessage("Drafts"),
    "viewsFilterPublished": MessageLookupByLibrary.simpleMessage("Published"),
    "viewsFooter": MessageLookupByLibrary.simpleMessage(
      "Views are kept in Studio on this computer. The broker holds the data they show.",
    ),
    "viewsGroupBrowser": MessageLookupByLibrary.simpleMessage("In a browser"),
    "viewsLab": MessageLookupByLibrary.simpleMessage("Views lab"),
    "viewsLabNote": MessageLookupByLibrary.simpleMessage(
      "GenUI prototype: a stored A2UI document drawn with live values.",
    ),
    "viewsLive": MessageLookupByLibrary.simpleMessage("live"),
    "viewsMayWrite": MessageLookupByLibrary.simpleMessage("May set values"),
    "viewsMayWriteNote": MessageLookupByLibrary.simpleMessage(
      "Off: the view only shows. On: its controls set values and run actions, each after a confirm and within the viewer\'s own rights.",
    ),
    "viewsMore": MessageLookupByLibrary.simpleMessage("More"),
    "viewsNeverPublished": MessageLookupByLibrary.simpleMessage(
      "never published",
    ),
    "viewsNew": MessageLookupByLibrary.simpleMessage("New view"),
    "viewsNewDescription": MessageLookupByLibrary.simpleMessage("Description"),
    "viewsNewId": m709,
    "viewsNewIdNone": MessageLookupByLibrary.simpleMessage(
      "Type a name with a letter or a digit.",
    ),
    "viewsNewName": MessageLookupByLibrary.simpleMessage("Name"),
    "viewsNewNameHint": MessageLookupByLibrary.simpleMessage("Pump station"),
    "viewsNewStart": MessageLookupByLibrary.simpleMessage("Start from"),
    "viewsNewTags": MessageLookupByLibrary.simpleMessage("Tags"),
    "viewsNewTagsHint": MessageLookupByLibrary.simpleMessage("line2, water"),
    "viewsNewTitle": MessageLookupByLibrary.simpleMessage("New view"),
    "viewsNo": MessageLookupByLibrary.simpleMessage("no, it only shows"),
    "viewsNoChecks": MessageLookupByLibrary.simpleMessage(
      "Nothing is checked yet.",
    ),
    "viewsNoData": MessageLookupByLibrary.simpleMessage("no data"),
    "viewsNoImage": MessageLookupByLibrary.simpleMessage("no picture"),
    "viewsNone": MessageLookupByLibrary.simpleMessage(
      "No views yet. New view starts one.",
    ),
    "viewsNoneFiltered": MessageLookupByLibrary.simpleMessage(
      "No view matches this filter.",
    ),
    "viewsOpen": MessageLookupByLibrary.simpleMessage("open"),
    "viewsOpening": MessageLookupByLibrary.simpleMessage(
      "Opening the views lab…",
    ),
    "viewsOpens": MessageLookupByLibrary.simpleMessage("Who may open"),
    "viewsOpensHint": MessageLookupByLibrary.simpleMessage(
      "Company groups: OT-Engineers, Operators — empty: everyone who logs in",
    ),
    "viewsOpensKnown": MessageLookupByLibrary.simpleMessage(
      "Groups Studio knows",
    ),
    "viewsOpensLegacy": m710,
    "viewsOpensNote": MessageLookupByLibrary.simpleMessage(
      "Only people of these company groups (and admins) open the published view; a local account opens it only when no group is named. This decides who sees the screens, not the data: each value and action still needs the viewer\'s own rights.",
    ),
    "viewsPagesCount": m711,
    "viewsPaste": MessageLookupByLibrary.simpleMessage("Paste JSONL"),
    "viewsPasted": MessageLookupByLibrary.simpleMessage("Pasted"),
    "viewsPortConfirm": MessageLookupByLibrary.simpleMessage("Change"),
    "viewsPortLabel": MessageLookupByLibrary.simpleMessage("Port"),
    "viewsPortNote": MessageLookupByLibrary.simpleMessage(
      "A number from 1024 to 65535. Links copied before stop working.",
    ),
    "viewsPortTitle": MessageLookupByLibrary.simpleMessage(
      "Port of the shared views",
    ),
    "viewsProject": MessageLookupByLibrary.simpleMessage("Project"),
    "viewsPublished": m712,
    "viewsRefine": MessageLookupByLibrary.simpleMessage(
      "Apply the refine turn",
    ),
    "viewsRemoveMessage": m713,
    "viewsRemoveTitle": MessageLookupByLibrary.simpleMessage(
      "Remove this view?",
    ),
    "viewsResult": MessageLookupByLibrary.simpleMessage("Last action"),
    "viewsResultNoPage": m714,
    "viewsResultRan": m715,
    "viewsResultRanAnswer": m716,
    "viewsResultWrote": m717,
    "viewsRun": MessageLookupByLibrary.simpleMessage("Run"),
    "viewsRunning": MessageLookupByLibrary.simpleMessage("running"),
    "viewsSample": MessageLookupByLibrary.simpleMessage("Sample"),
    "viewsSave": MessageLookupByLibrary.simpleMessage("Save"),
    "viewsSaveProject": MessageLookupByLibrary.simpleMessage("Save to Studio"),
    "viewsShareBusy": m718,
    "viewsShareFailed": MessageLookupByLibrary.simpleMessage(
      "On, but not served: the server did not start. See the log.",
    ),
    "viewsShareNoViewer": MessageLookupByLibrary.simpleMessage(
      "On, but not served: this build of Studio has no viewer.",
    ),
    "viewsShow": MessageLookupByLibrary.simpleMessage("Show"),
    "viewsStopped": MessageLookupByLibrary.simpleMessage("stopped"),
    "viewsStudioStyle": MessageLookupByLibrary.simpleMessage("Studio\'s"),
    "viewsSubtitle": MessageLookupByLibrary.simpleMessage(
      "Screens you build for the people who run the plant: dashboards and mimic diagrams on live values.",
    ),
    "viewsTabChecks": MessageLookupByLibrary.simpleMessage("Checks"),
    "viewsTabData": MessageLookupByLibrary.simpleMessage("Data"),
    "viewsTabMessages": MessageLookupByLibrary.simpleMessage("A2UI"),
    "viewsTemplateDemo": MessageLookupByLibrary.simpleMessage("Demo plant"),
    "viewsTemplateEmpty": MessageLookupByLibrary.simpleMessage("Empty"),
    "viewsTitle": MessageLookupByLibrary.simpleMessage("Views"),
    "viewsUncertain": MessageLookupByLibrary.simpleMessage("uncertain"),
    "viewsUnknownPart": m719,
    "viewsVersionLine": m720,
    "viewsWidthDesktop": MessageLookupByLibrary.simpleMessage("Desktop"),
    "viewsWidthPanel": MessageLookupByLibrary.simpleMessage("Panel 10\""),
    "viewsWidthPhone": MessageLookupByLibrary.simpleMessage("Phone"),
    "viewsWithdrawn": m721,
    "viewsWrite": MessageLookupByLibrary.simpleMessage("Write"),
    "viewsYes": MessageLookupByLibrary.simpleMessage("yes"),
    "waitNotRead": MessageLookupByLibrary.simpleMessage(
      "not read by this Studio",
    ),
    "waitNotReadNote": MessageLookupByLibrary.simpleMessage(
      "Answered in a form this Studio does not read; decide on the broker. See Problems.",
    ),
    "waitingInQuarantine": MessageLookupByLibrary.simpleMessage(
      "Waiting in quarantine",
    ),
    "waitingToBeLetIn": m722,
    "warnLiveTable": MessageLookupByLibrary.simpleMessage(
      "This variable takes its table from a wire, so the engine refuses to edit it. Disconnect its input, or pick another variable.",
    ),
    "warnNoTable": MessageLookupByLibrary.simpleMessage(
      "No table variable of this flow has this id",
    ),
    "wasValue": m723,
    "wasWord": MessageLookupByLibrary.simpleMessage("was"),
    "watchGroup": MessageLookupByLibrary.simpleMessage("Watch group"),
    "watchGroups": m724,
    "waysCaution": m725,
    "waysNote": MessageLookupByLibrary.simpleMessage(
      "A pick is a new ask. Its plan is checked and waits for your approval, step by step.",
    ),
    "waysOut": MessageLookupByLibrary.simpleMessage("Ways out"),
    "welcomeRoleByHand": m726,
    "welcomeRolesFromGroups": m727,
    "welcomeUser": m728,
    "whatItRead": MessageLookupByLibrary.simpleMessage("What it read"),
    "whyAnnounce": MessageLookupByLibrary.simpleMessage(
      "The broker may have gateway.announce off (hardened sites), or its gateway listens on loopback only.",
    ),
    "whyBring": MessageLookupByLibrary.simpleMessage(
      "Bring your own package only when it is not in the official list. A zip, a URL or a Git repository with a built package, or one component.",
    ),
    "whyBringBackup": MessageLookupByLibrary.simpleMessage(
      "A link backup is one file with what a link needs to come back. Studio reads its manifest here; the broker checks all of it as a new link.",
    ),
    "whyBroker": MessageLookupByLibrary.simpleMessage("Broker"),
    "whyCheck": MessageLookupByLibrary.simpleMessage(
      "Before anything is installed, the archive and what is in it are checked: size, paths, the manifest and its fields, the protocol version, which hosts it has binaries for.",
    ),
    "whyChoose": MessageLookupByLibrary.simpleMessage(
      "Most links come from the official list: a driver built into wyrmd or a package from your repository. Bring your own package only when it is not there.",
    ),
    "whyDeauthorized": MessageLookupByLibrary.simpleMessage("Deauthorized"),
    "whyFailed": MessageLookupByLibrary.simpleMessage(
      "The broker answered success: false. Its message tells why.",
    ),
    "whyInstalled": MessageLookupByLibrary.simpleMessage(
      "It runs, has its own identity and has declared its branch.",
    ),
    "whyInstalling": MessageLookupByLibrary.simpleMessage(
      "This takes a few seconds. You can leave; it continues.",
    ),
    "whyMulticast": MessageLookupByLibrary.simpleMessage(
      "Multicast does not cross this network: guest Wi-Fi, a VPN, or a VLAN without an mDNS reflector.",
    ),
    "whyNew": MessageLookupByLibrary.simpleMessage("New"),
    "whyNotRead": MessageLookupByLibrary.simpleMessage("not read"),
    "whyPermission": MessageLookupByLibrary.simpleMessage(
      "Studio may not be allowed to see the local network.",
    ),
    "whyPermissionIos": MessageLookupByLibrary.simpleMessage(
      "Studio may not be allowed to see the local network. iOS: Settings › Privacy & Security › Local Network.",
    ),
    "whyPermissionMac": MessageLookupByLibrary.simpleMessage(
      "Studio may not be allowed to see the local network. macOS: System Settings › Privacy & Security › Local Network.",
    ),
    "whyRunBackup": MessageLookupByLibrary.simpleMessage(
      "Keep its id to restore it, or give a new one to make a second link. The mode is the one it ran in.",
    ),
    "whyRunCustom": MessageLookupByLibrary.simpleMessage(
      "Choose the broker. Only brokers whose host the package was built for can take it; how it runs is set by the package kind.",
    ),
    "whyRunOfficial": MessageLookupByLibrary.simpleMessage(
      "Choose the broker, then how the link runs on it. A built-in driver can run inside the broker, as its own process or on another machine.",
    ),
    "whyType": MessageLookupByLibrary.simpleMessage(
      "You can always type the address, or open a link or a code from the broker’s System page.",
    ),
    "windowClose": MessageLookupByLibrary.simpleMessage("Close window"),
    "windowMaximize": MessageLookupByLibrary.simpleMessage("Maximize"),
    "windowMinimize": MessageLookupByLibrary.simpleMessage("Minimize"),
    "windowRestore": MessageLookupByLibrary.simpleMessage("Restore"),
    "wordOrderReason": MessageLookupByLibrary.simpleMessage(
      "Set by the data type: its _wswap, _bswap or _wbswap suffix.",
    ),
    "wouldRun": m729,
    "wouldSend": m730,
    "wouldWrite": m731,
    "writableNeeds": m732,
    "wrongPassword": MessageLookupByLibrary.simpleMessage(
      "User or password is wrong. Ask an administrator to reset it; the gateway never sends it by mail.",
    ),
    "wsAccess": MessageLookupByLibrary.simpleMessage("Access"),
    "wsAssistant": MessageLookupByLibrary.simpleMessage("Assistant"),
    "wsExplorer": MessageLookupByLibrary.simpleMessage("Explorer"),
    "wsFlows": MessageLookupByLibrary.simpleMessage("Flows"),
    "wsHistory": MessageLookupByLibrary.simpleMessage("History"),
    "wsLinks": MessageLookupByLibrary.simpleMessage("Links"),
    "wsSites": MessageLookupByLibrary.simpleMessage("Sites"),
    "wsSystem": MessageLookupByLibrary.simpleMessage("System"),
    "wsViews": MessageLookupByLibrary.simpleMessage("Views"),
    "wyrmdOn": m733,
    "yes": MessageLookupByLibrary.simpleMessage("yes"),
    "youTag": MessageLookupByLibrary.simpleMessage("YOU"),
    "yourAnswers": MessageLookupByLibrary.simpleMessage("Your answers"),
    "yourAnswersNote": MessageLookupByLibrary.simpleMessage(
      "Your answers. Click a step on the left to change one.",
    ),
    "yourUpstream": MessageLookupByLibrary.simpleMessage("your upstream"),
    "zipFile": MessageLookupByLibrary.simpleMessage("Zip file"),
  };
}
