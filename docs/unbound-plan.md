# Plan: HX Unbound support

How to bring what HX Edit Unbound does into fretwire: custom blocks, custom Global Settings, action
menu items, NAM captures and gear pictures. This is a plan. Nothing here has been run against a
pedal from fretwire yet; [Not checked yet](#not-checked-yet) lists what that leaves open.

Read from `Suddl3/hx-edit-unbound` `f6cba6c` (v0.11.0), `Suddl3/hx-unbound-floor` `c1e0451` and
`einkahumor/hx-unbound-floor` `69adfef` (`hx-unbound-for-all`), all as of 2026-12-28.

## Branches

| Branch | Holds | Starts from |
| --- | --- | --- |
| `unbound/declarations` | the four `floor-custom-firmware` commits on current master, and this plan | `master` |
| `unbound/nam` | the NAM crate | `unbound/declarations` |
| `unbound/gear-pictures` | gear pictures | `unbound/declarations` |

`floor-custom-firmware` is the older copy of the first four commits and is left as it was.

## The main idea: ask the pedal

Unbound firmware answers **editor command `0x4f`** with a description of itself:

| Key | What |
| --- | --- |
| `fmt`, `ver` | reply format (1) and release number |
| `blocks` | `[preset id, DSP cost]` for each **NAM** block in the build; cost / 100 is fretwire's `load` |
| `feat` | words such as `pair`, `meter`, `art`, `line` / `real`, `blk` |
| `store` | the capture store's format, kinds and versions, when the build has one |
| `set` | every Unbound setting: id, storage, range, default, labels, page |
| `mf` | 4096 bytes on which pictures are on the pedal |

Stock firmware answers with an error, which simply means "stock".

This has to replace choosing a table by USB product id and `FRETWIRE_FLOOR_EXTRAS=1`, because the
same number means different things on different builds:

| Number | One build | Another |
| --- | --- | --- |
| block 383 | Hard Gate sidechain, stereo (CE1, NUM3) | NAM A2 Full (current) |
| block 382 | Hard Gate sidechain, mono (Floor) | NAM Lite 20 (LT) |
| setting 120 | Key Listen Output, a plain value (CE1) | a *pack word* holding several settings (current) |
| setting 74 | DSP Meter Blocks (CE1) | moved into pack word 58 (current) |

**The crate we have describes CE1, which the firmware's `STATUS.md` now lists under "never flash".**
With the variable set on a current build, changing Key Listen Output would write a plain number over
pack word 120. No setting lives in that word today, so nothing would be lost yet, but the change
would not do anything either. Leave the variable off on current builds until step 2 is in.

### Sidechain blocks

`blocks` does not list the 38 sidechain blocks. They can still be recognised on current firmware:
`set` carries a label for Key Listen Output (`0xBD`) only when the build has it, and the build
script only allows it together with the sidechain blocks.

That says they are there, not which list of key sources they use, and that list has changed between
builds (presets store the position in it). A `feat` word with a number, say `sc2`, would settle it.
It costs about four bytes of a table that has a 256-byte limit.

## Crates

### 1. `fretwire-unbound`: the declarations

`fretwire-floor-extras` renamed and grown, since it will cover more than settings and more than the
Floor. Pure data and parsing, no USB. Still behind an opt-in cargo feature.

```rust
/// The 0x4f reply. Unknown keys are ignored; an unknown `fmt` means "do not use".
pub struct Identity { blocks: Vec<(u16, u32)>, feat: Vec<String>, store: Option<StoreInfo>, settings: Option<PackedSettings> }

/// One custom block.
pub struct Block {
    id: u16,                      // preset id: the number a preset stores
    symbol: &'static str,         // "HD2_GateHardGateKeyMono"
    name: &'static str,
    category: i64,
    load: f64,
    like: Option<&'static str>,   // stock model whose parameters come first
    params: &'static [Param],     // the ones the firmware adds
    when: When,                   // Reported (NAM) | Sidechain
}

/// One item for the action menu.
pub struct Action { id: &'static str, label: &'static str, when: When, run: ActionKind }
```

- **Parameters are inherited.** A sidechain block is its stock effect plus Key, Low Cut, High Cut
  and Key Listen. A NAM block borrows its knobs from stock amp models in the same way. `like` takes
  ranges and labels from the user's own imported data, so no Line 6 data goes in the repo.
- **Settings are built from `set`**, not typed in. A setting is a bit field inside a pack word:
  read the word (op 24), change the field, write the word (op 25), read it back. The ids in `set`
  are virtual and must never be written as setting ids.
- **First action: Clear Listen**, which turns Key Listen off wherever it is on (the firmware allows
  one block at a time). An ordinary parameter edit does it, so it needs no new command.

### 2. `fretwire-nam`: captures

No USB in this crate either; the session calls live in `fretwire-core`.

- Read a `.nam` file, find the A2 Lite model in it (3 channels, 1871 weights, 48 kHz), say clearly
  why a file is refused.
- Build the 2048-sample capture image. It has the size of a User IR, so
  `Session::ir_upload` can already carry it.
- The capture store's types: kinds, layers, versions, error codes, and the request bodies for
  command `0x13`.
- Which block plays which version:

| Block | Id | Load | Plays |
| --- | --- | --- | --- |
| NAM A2 Lite | 380 | 36.0 (32.5 on some builds) | original, Light 16, Lighter 14 |
| NAM Lite 16 | 516 | 28.0 | Light 16, Lighter 14 |
| NAM Lite 14 | 572 | 25.75 | Lighter 14 |
| NAM Pedal | 768 | 7.5 | pedal |
| NAM A2 Full | 383 | 1.0, plus its engine 517 at 75.0 | full |

Making Light 16, Lighter 14 and Pedal versions means **training** a network. That stays outside
fretwire: accept versions already made, do not make them. NAM Full comes last, as its engine fills a
whole DSP and the firmware has rules on where it may go.

### 3. `fretwire-gear`: gear pictures

fretwire already draws an icon for every model (`docs/icons.md`) and ships no artwork. Keep both.
Pictures become an optional layer on top:

- The user points fretwire at an art folder. The crate indexes it, matches model symbols and capture
  names to pictures, and hands out the bytes. No folder or no match: the drawn icon, as today.
- For a capture: the user's own choice, else the longest keyword match in its name, else a generic
  picture that stays the same for that name.
- `ModelIcon.svelte` is the only component that has to know.

**Leave out: sending pictures to the pedal.** They live in raw eMMC sectors past the firmware's
partitions, which is too close to what `docs/safety.md` rules out. Suddl3's tools do that job.

## Changes to the existing crates

Small and naming no custom firmware, so they can be offered upstream on their own:

| Where | Change |
| --- | --- |
| `fretwire-core` session | a request on the edit channel that reassembles a long reply. The `0x4f` reply is over 4 KB, and `probe_edit` reads one frame |
| `fretwire-core` session | after connecting, a hook that lets an add-on adjust the catalog and settings table for *this* pedal |
| `fretwire-data` symbols | `DeviceSymbols` is a plain list, so ids past its end need an overlay: replace 380, add 834 to 865 |
| `fretwire-core` catalog | the same overlay for names, categories, loads and parameter details |
| `fretwire-protocol` settings | a setting's address is an id *or* a field in a word |
| UI | an Actions menu (there is none today), filled from the backend |
| CI and `.githooks/pre-push` | they list crates by name and do not run `fretwire-floor-extras`; add each new crate |

No new transport is needed. The `type` in fretwire's message header is the pedal's service number (6
editor, 2 librarian), so `0x4f` goes the way settings do and `0x13` the way IR commands do.

## Order

Each step is usable on its own, and nothing writes until reading works.

| # | Step | Writes to the pedal? | Done when |
| --- | --- | --- | --- |
| 1 | `fretwire identify`: send `0x4f`, print the reply | no | a real reply is saved as a test fixture |
| 2 | Settings from `set`; delete the CE1 table and the variable | settings | one setting changed and read back, its neighbours in the word unchanged |
| 3 | Block overlay: NAM and sidechain blocks named, with parameters and load | a scratch preset | a preset with each kind reads correctly and survives a save |
| 4 | Actions menu with Clear Listen | edit buffer | it turns Key Listen off in whichever block has it on |
| 5 | `.nam` to image, offline | no | byte-identical to the existing converter for several captures |
| 6 | Captures to User IR slots | IR slots | the capture plays |
| 7 | Capture store: list | no | matches what Unbound shows |
| 8 | Capture store: send, replace, delete | capture store | read-back matches; an occupied number is refused unless asked |
| 9 | Capture library page, versions per amp, amp per snapshot | edit buffer | |
| 10 | Gear pictures | no | |

Steps 5 and 10 need no pedal and can go in parallel with 1 to 4.

Later, if wanted: TONE3000 browsing, matching preset levels by measuring over USB, a Focus view.

## To decide

1. **Permission.** `hx-edit-unbound`, and `hx-edit-nam` which it grew from, carry no licence. The
   firmware and the `.nam` converter are GPL-3.0-or-later. fretwire is MIT OR Apache-2.0. Writing our
   own code from the documented formats is the plan. Copying or translating their code, or shipping
   their pictures, needs the authors' agreement. The capture picture rules (`icons.json`) fall under
   that too.
2. **CE1 and older test builds.** Suggested: drop them, and support builds that answer `0x4f`.
3. **Where it lives.** Suggested: the three crates stay in the fork, and only the neutral changes
   above are offered upstream.

## Not checked yet

- `0x4f` and `0x13` have not been sent from fretwire. The routes above come from comparing headers.
- The store's wire format has keys its own source marks as inferred or assumed. Step 7 checks them.
- The sidechain blocks' ids, costs and parameters come from the firmware's build files, not a pedal.
- Whether a backup should include the capture store and pack words. fretwire's does not know either.
