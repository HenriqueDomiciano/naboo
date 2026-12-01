# Naboo SCPI Command Reference

## Overview

`Naboo` exposes a SCPI interface over USB backed by an `Instrument` state struct managing **9 digital output channels** (`CHANNEL_COUNT = 9`, mapped 1-indexed as channels `1` through `9`).

Each channel has its own step queue (up to 256 steps), its own repeat count, and its own worker task. Queueing steps never touches the pins. Pins change only after `DIGital:EXECute`.

Commands are terminated with `\n`. Only queries (ending in `?`) return data.

---

## Quick Reference

| Command | Purpose | Parameters | Typical Output |
| :--- | :--- | :--- | :--- |
| `*IDN?` | Identify instrument | None | `HenriqueDomiciano,Naboo,0001,1.0.0` |
| `DIGital:ON` | Queue a HIGH step | `<ch>[,<duration_ms>]` | None |
| `DIGital:OFF` | Queue a LOW step | `<ch>[,<duration_ms>]` | None |
| `DIGital:QUEue?` | Read queued steps | `<ch>` | `0` or `<state>,<ms>,...` |
| `DIGital:REPeat` | Set repeat count | `<ch>,<count>` | None |
| `DIGital:REPeat?` | Read repeat count | `<ch>` | `<count>` |
| `DIGital:EXECute` | Start queued runs | `[<ch>]` (omit = all) | None |
| `DIGital:EXECute:STATe?` | Read running-channel bitmask | None | `0` (idle) or `1..=511` |
| `DIGital:EXECute:ABORt` | Stop runs, drive pins LOW | `[<ch>]` (omit = all) | None |
| `DIGital:STATe?` | Read live pin state | `<ch>` | `0` or `1` |
| `DIGital:RESet` | Clear one channel's queue | `<ch>` | None |
| `DIGital:CLEar` | Clear all queues | None | None |

---

## Supported Commands

### 1. `*IDN?`

Queries the instrument identification string.

* **Type**: Query only
* **Parameters**: None
* **Behavior**: Writes `"HenriqueDomiciano,Naboo,0001,1.0.0"` to the response and finishes.

---

### 2. `DIGital:ON` / `DIGital:OFF`

Appends a `Step` with `state = true` (`ON`) or `state = false` (`OFF`) to the specified channel's queue.

* **Type**: Event (command)
* **Parameters**:
  1. `channel` (`usize`, required in practice): 1-based channel number (`1..=9`). Defaults to `0` if omitted or unparsed, which fails validation.
  2. `duration_ms` (`u32`, optional): Step duration in milliseconds. Defaults to `0` if omitted or unparsed.
* **Behavior**:
  * Validates `1 <= channel <= 9`.
  * Pushes the step onto the channel's queue.
  * Does **not** drive the pin or signal the worker until `DIGital:EXECute` is called.
* **Errors**:
  * `IllegalParameterValue` if `channel == 0` or `channel > 9`.
  * `OutOfMemory` if the channel's queue already holds 256 steps.

---

### 3. `DIGital:STATe?`

Queries the current live output state of a channel.

* **Type**: Query
* **Parameters**:
  1. `channel` (`usize`): 1-based channel number (`1..=9`). Defaults to `0` if omitted or unparsed, which fails validation.
* **Behavior**:
  * Validates `1 <= channel <= 9`.
  * Returns `1` if the pin is high (from `gpio_bitmap`), `0` if low.
* **Errors**:
  * `IllegalParameterValue` if `channel == 0` or `channel > 9`.

---

### 4. `DIGital:QUEue?`

Queries the steps currently buffered for a channel.

* **Type**: Query
* **Parameters**:
  1. `channel` (`usize`, required): 1-based channel number (`1..=9`).
* **Behavior**:
  * If the queue is empty, responds with `0`.
  * Otherwise emits each step as `<state>,<duration_ms>` pairs: `1,100,0,200,...`
* **Errors**:
  * `MissingParameter` if `channel` cannot be read.
  * `IllegalParameterValue` if `channel == 0` or `channel > 9`.

---

### 5. `DIGital:REPeat` / `DIGital:REPeat?`

Sets or reads how many times a channel plays its queued sequence once executed.

* **Type**: Event (set) and Query (read)
* **Parameters**:
  * Set: `<channel>,<count>`
  * Query: `<channel>`
* **Behavior**:
  * `count = 1` runs the sequence once. This is the default.
  * `count = N` plays the whole sequence `N` times back to back.
  * `count = 0` repeats until aborted with `DIGital:EXECute:ABORt`.
  * The count is stored per channel and read when `DIGital:EXECute` starts the run. Changing it during a run does not affect that run.
  * Reset to `1` by `DIGital:CLEar` (all channels) and `DIGital:RESet` (that channel).
* **Errors**:
  * `MissingParameter` if `channel` or `count` is missing.
  * `IllegalParameterValue` if `channel == 0` or `channel > 9`.

---

### 6. `DIGital:EXECute`

Starts the queued sequences.

* **Type**: Event (command)
* **Parameters**:
  Optional:
  1. `channel` (`usize`): 1-based channel number (`1..=9`). If omitted, all channels with a non-empty queue are started.
* **Behavior**:
  * Builds the run set from channels that are both selected and have a non-empty queue.
  * Does nothing (and returns no error) if the run set is empty.
  * Marks the run set in `execution_bitmap`, then signals each channel's worker with a copy of its steps and its repeat count.
  * Channels already running are not disturbed. Starting channel 2 while channel 1 is running is allowed.
  * Leaves queue contents intact. Sending `DIGital:EXECute` again replays the same sequence.
* **Errors**:
  * `IllegalParameterValue` if `channel == 0` or `channel > 9`, or if a parameter is present but invalid.
  * `TriggerError` if any channel in the run set is still running. Nothing is started in that case.

---

### 7. `DIGital:EXECute:STATe?`

Returns which channels are currently running, as a bitmask.

* **Type**: Query
* **Parameters**: None
* **Behavior**:
  * Bit `n-1` is set while channel `n` is running (channel 1 = `1`, channel 2 = `2`, channel 3 = `4`, ...).
  * Returns `0` when everything is idle. Maximum value is `511`.
  * A channel's bit clears when its run finishes or is aborted.
  * A channel with `REPeat 0` stays set until aborted.

---

### 8. `DIGital:EXECute:ABORt`

Stops running channels.

* **Type**: Event (command)
* **Parameters**:
  Optional:
  1. `channel` (`usize`): 1-based channel number (`1..=9`). If omitted, every running channel is aborted.
* **Behavior**:
  * Interrupts the current step (the worker is not left waiting for the step timer).
  * Drives the aborted pins LOW and clears their bits in `gpio_bitmap` and `execution_bitmap`.
  * Does not clear queues or repeat counts.
  * Aborting an idle channel does nothing.
* **Errors**:
  * `IllegalParameterValue` if `channel == 0` or `channel > 9`.

---

### 9. `DIGital:RESet`

Clears the queue of one channel.

* **Type**: Event (command)
* **Parameters**:
  1. `channel` (`usize`, required): 1-based channel number (`1..=9`).
* **Behavior**:
  * Clears that channel's queue and resets its repeat count to `1`.
  * Does not stop a run in progress. Use `DIGital:EXECute:ABORt` for that.
* **Errors**:
  * `IllegalParameterValue` if `channel == 0` or `channel > 9`.

---

### 10. `DIGital:CLEar`

Clears all queued steps across every channel.

* **Type**: Event (command)
* **Parameters**: None
* **Behavior**:
  * Clears every queue and resets every repeat count to `1`.
  * Does not stop runs in progress.

---

## Typical Workflows

### Single pulse

```text
DIGital:CLEar
DIGital:ON 1,250
DIGital:OFF 1,250
DIGital:EXECute
DIGital:EXECute:STATe?
DIGital:STATe? 1
```

### Blink 10 times

```text
DIGital:CLEar
DIGital:ON 1,100
DIGital:OFF 1,400
DIGital:REPeat 1,10
DIGital:EXECute 1
```

### Run until stopped

```text
DIGital:REPeat 2,0
DIGital:EXECute 2
DIGital:EXECute:ABORt 2
```

### Start one channel, leave the others queued

```text
DIGital:EXECute 3          # only channel 3
DIGital:EXECute            # later: starts every other non-empty channel
```

---

## Tree & Shorthand Notes

* The tree is `SCPI_THREE`:

```text
*IDN?
DIGital
├── ON
├── OFF
├── STATe
├── QUEue
├── REPeat
├── CLEar
├── RESet
└── EXECute
    ├── (default leaf)   -> DIGital:EXECute [<ch>]
    ├── STATe
    └── ABORt
```

* **Query marker.** A trailing `?` is not part of a node name. The parser reads it as a separate token and calls the handler's `query()` instead of `event()`. So the node is named `STATe`, and `DIGital:STATe?` selects its query form. Naming a node `STATe?` makes it unreachable and returns `UndefinedHeader`. `*IDN?` is registered as in the original code.
* **Default leaf.** `DIGital:EXECute` with nothing after it is handled by a leaf with an empty name and `default: true` inside the `EXECute` branch. Putting `default` on the branch itself has no effect.
* **Same-name nodes.** Do not register a leaf and a branch with the same name. The first match wins, so the other is unreachable.
* **Abbreviations.** Uppercase letters are the minimum required abbreviation and lowercase letters are optional: `DIG:ON`, `DIG:QUE? 1`, `DIG:EXEC:STAT?`, `DIG:EXEC:ABOR`, `DIG:REP 1,5`. Matching is case-insensitive.
* **Error queue.** Every failed command pushes its error into `Instrument.errors` (up to 8). `run()` does this itself, so handlers and the USB task must not push errors again.