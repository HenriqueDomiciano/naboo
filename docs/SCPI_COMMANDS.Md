# Naboo SCPI Command Reference

## Overview

`Naboo` exposes a SCPI interface over USB backed by an `Instrument` state struct managing **9 digital output channels** (`CHANNEL_COUNT = 9`, mapped 1-indexed as channels `1` through `9`).

--- 
## Supported Commands

### 1. `*IDN?`

Queries the instrument identification string.

* **Type**: Query only
* **Parameters**: None
* **Behavior**: Writes `"HenriqueDomiciano,Naboo,0001,1.0.0"` to the response and finishes.

---

### 2. `DIGital:ON` / `DIGital:OFF`

Appends a `Step` with `state = true` (`ON`) or `state = false` (`OFF`) to the specified channel's step queue.

* **Type**: Event (command)
* **Parameters**:
  1. `channel` (`usize`, required in practice): 1-based channel number (`1..=9`). Defaults to `0` if omitted/unparsed, which fails validation.
  2. `duration_ms` (`u32`, optional): Step duration in milliseconds. Defaults to `0` if omitted/unparsed.
* **Behavior**:
  * Validates `1 <= channel <= 9`.
  * Pushes the step in to the Queue 
  * Does **not** immediately drive the pin or signal worker tasks until `DIGital:EXECute` is called.
* **Errors**:
  * `ErrorCode::IllegalParameterValue` if `channel == 0` or `channel > 9`.
  * `ErrorCode::OutOfMemory` if `queues[channel - 1]` already holds 256 steps.

---

### 3. `DIGital:STATe?`

Queries the current live output state of a channel.

* **Type**: Query
* **Parameters**:
  1. `channel` (`usize`): 1-based channel number (`1..=9`). Defaults to `0` if omitted/unparsed, which fails validation.
* **Behavior**:
  * Validates `1 <= channel <= 9`.
  * Returns `1` if the GPIO  is set, or `0` if clear.
* **Errors**:
  * `ErrorCode::IllegalParameterValue` if `channel == 0` or `channel > 9`.

---

### 4. `DIGital:QUEue?`

Queries the queued `Step` entries currently buffered for a channel.

* **Type**: Query
* **Parameters**:
  1. `channel` (`usize`, required): 1-based channel number (`1..=9`).
* **Behavior**:
  * Validates that `channel` is present and satisfies `1 <= channel <= 9`.
  * If queue is empty, responds with `0`.
  * Otherwise, emits each queued `Step` sequentially as `u8` state (`1` or `0`) followed by `u32` `duration_ms` (`<state>,<duration_ms>,...`), then finishes the response.
* **Errors**:
  * `ErrorCode::MissingParameter` if `channel` cannot be read from parameters.
  * `ErrorCode::IllegalParameterValue` if `channel == 0` or `channel > 9`.

---

### 5. `DIGital:EXECute`

Dispatches non-empty channel queues to their corresponding channel signals.

* **Type**: Event (command)
* **Parameters**: None
* **Behavior**:
  * Iterates over channels.
  * For each channel where steps are valid, calls for execution of gpio operations.
  * Leaves queues contents intact in (does not clear the queue).

---

### 6. `DIGital:CLEar`

Clears all queued steps across every channel.

* **Type**: Event (command)
* **Parameters**: None
* **Behavior**:
  * Calls `.clear()` on every queue and cleans the queue.

---

### 7. `DIGital:EXECute:STATe?`

Return the current state of execution via an bitmap 

* **Type** Query 
* **Parameters**: None
* **Behavior**: 
    * Shows the current execution state for each gpio
---

### 8. `DIGital:RESet`

* **Type**: Event (command)
* **Parameters**:
  1. `channel` (`usize`, required in practice): 1-based channel number (`1..=9`). Defaults to `0` if omitted/unparsed, which fails validation.
* **Behavior**:
  * Validates `1 <= channel <= 9`.
  * Resets the queue of that specific channel 
  * Does not stop current execution
* **Errors**:
  * `ErrorCode::IllegalParameterValue` if `channel == 0` or `channel > 9`.

---

### 9. `DIGital:EXECute:ABORt`

* **Type**: Event (command)
* **Parameters**:
  Optional: 
  1. `channel` (`usize`, required in practice): 1-based channel number (`1..=9`). If not channel is passed all tasks gpio executions are aborted and the pins are drived low. 
* **Behavior**:
  * Abort specific channel or all current executing channels
  * Set requested gpios to Low state

## Tree & Shorthand Notes

* `SCPI_THREE` defines `*IDN?`, `DIGital:EXECute`, `DIGital:CLEar`, and the `DIGital#` branch (`ON`, `OFF`, `STATe?`, `QUEue?`), with `default: true` on `*IDN?`, `DIGital#`, and `DIGital:STATe?`.
* In `scpi` tree names, uppercase prefixes (`DIG`, `ON`, `OFF`, `STAT`, `QUE`, `EXEC`, `CLE`) indicate minimum required abbreviations, lowercase letters indicate optional trailing characters, and `#` denotes a numeric suffix in the node name.