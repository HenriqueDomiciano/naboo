# Naboo

**Naboo** is an RP2040-based digital output controller written in Rust using the [Embassy](https://embassy.dev/) async embedded framework and a SCPI command interface over USB. It provides deterministic, queued digital pulse sequencing across **9 independent channels** (`CHANNEL_COUNT = 9`).

---

## Features

* **9 Digital Output Channels (`1..=9`):** Independently programmable GPIO channels backed by async Embassy worker tasks.
* **Buffered Step Sequencing:** Queue up to **256 steps** (`state` + `duration_ms`) per channel before triggering synchronized execution.
* **SCPI Interface over USB:** Standard SCPI command parsing with short/long keyword support, command chaining, and IEEE 488.2 identification (`*IDN?`).
* **Lock-Free Live State & Execution Monitoring:** Uses `AtomicU32` bitmasks (`gpio_bitmap` and `execution_bitmap`) to track live pin states and active channel execution in real time.
* **Bounded Error Reporting:** Captures SCPI parsing and runtime errors (`IllegalParameterValue`, `MissingParameter`, `OutOfMemory`, `TriggerError`) in a fixed-capacity buffer.

---

## Architecture Overview

| Component | Description |
| :--- | :--- |
| **`Instrument<'a>`** | Core SCPI device state holding per-channel step queues, error buffer, and references to shared signals and atomic bitmaps. |
| **`Step`** | Represents a single digital transition: `{ state: bool, duration_ms: u32 }` (`duration_ms` defaults to `0` if omitted). |
| **`queues`** | `[Vec<Step, 256>; 9]` — Per-channel FIFO/sequence buffers (1-indexed externally as `1..=9`). |
| **`signals`** | `&'a [Signal<CriticalSectionRawMutex, Vec<Step, 256>>; 9]` — Dispatches cloned step queues to channel worker tasks upon `DIGital:EXECute`. |
| **`gpio_bitmap`** | `&'a AtomicU32` — Bitmask reflecting live GPIO output states (`bit (channel - 1)` = `1` for HIGH, `0` for LOW). |
| **`execution_bitmap`** | `&'a AtomicU32` — Bitmask tracking channels currently executing a queued sequence (`0` when all channels are idle). |
| **`errors`** | `ArrayVec<Error, 8>` — Bounded error queue populated via `Device::handle_error`. |

---

## Building & Flashing

### Prerequisites

* Rust toolchain with the `thumbv6m-none-eabi` target installed:
  ```bash
  rustup target add thumbv6m-none-eabi
  ```
* `probe-rs` or `elf2uf2-rs` for flashing the RP2040.

### Build

```bash
cargo build --release
```

### Flash & Monitor (via `probe-rs` / `defmt`)

```bash
cargo run --release
```

---

## SCPI Command Reference

### Supported Commands

| Command | Short Form | Type | Parameters | Description |
| :--- | :--- | :--- | :--- | :--- |
| `*IDN?` | `*IDN?` | Query | None | Returns `"HenriqueDomiciano,Naboo,0001,1.0.0"`. |
| `DIGital:ON` | `DIG:ON` | Event | `<ch>[,<duration_ms>]` | Queues a HIGH (`1`) step on channel `1..=9` (`duration_ms` defaults to `0`). |
| `DIGital:OFF` | `DIG:OFF` | Event | `<ch>[,<duration_ms>]` | Queues a LOW (`0`) step on channel `1..=9` (`duration_ms` defaults to `0`). |
| `DIGital:QUEue?` | `DIG:QUE?` | Query | `<ch>` | Returns `0` if empty, or `<state>,<duration_ms>,...` for queued steps on channel `1..=9`. |
| `DIGital:STATe?` | `DIG:STAT?` | Query | `<ch>` | Queries the live output state (`1` or `0`) of channel `1..=9` from `gpio_bitmap`. |
| `DIGital:EXECute` | `DIG:EXEC` | Event | None | Latches active channel mask into `execution_bitmap` and signals non-empty channel workers. |
| `DIGital:EXECute:STATe?` | `DIG:EXEC:STAT?` | Query | None | Returns the `u32` `execution_bitmap` (`0` when idle). |
| `DIGital:CLEar` | `DIG:CLE333333` | Event | None | Clears all queued steps across all 9 channels. |

### Error Codes

* **`IllegalParameterValue`:** Channel index is `0` or greater than `9`.
* **`MissingParameter`:** Required channel parameter omitted on `DIGital#:QUEue?`.
* **`OutOfMemory`:** Channel queue already contains `256` steps.
* **`TriggerError`:** `DIGital:EXECute` called while `execution_bitmap` is non-zero.


---

## Quick Start Examples

### Raw SCPI Session

```text
*IDN?
DIGital:CLEar
DIGital:ON 1,250
DIGital:OFF 1,250
DIGital:ON 3,500
DIGital:QUEue? 1
DIGital:EXECute
DIGital:EXECute:STATe?
DIGital:STATe? 1
```


### Already Available Client for the Board 
```bash
pip install naboo-py
```

### Python (`pyvisa`) Example

```python
import time
import pyvisa

rm = pyvisa.ResourceManager()
inst = rm.open_resource("USB0::...::INSTR")
inst.write_termination = "\n"
inst.read_termination = "\n"

try:
    print("Connected:", inst.query("*IDN?").strip())

    # Clear existing queues and stage pulses
    inst.write("DIGital:CLEar")
    inst.write("DIGital:ON 1,300")
    inst.write("DIGital:OFF 1,300")
    inst.write("DIGital:ON 3,600")

    print("Ch 1 queue:", inst.query("DIGital:QUEue? 1").strip())

    # Execute and poll until all channels finish
    inst.write("DIGital:EXECute")
    while int(inst.query("DIGital:EXECute:STATe?").strip()) != 0:
        print(
            "Bitmap:", inst.query("DIGital:EXECute:STATe?").strip(),
            "| Ch1:", inst.query("DIGital:STATe? 1").strip(),
        )
        time.sleep(0.05)
finally:
    inst.close()
    rm.close()
```
---
### Additional Docs

[SCPI command sheet](docs/SCPI_COMMANDS.Md)

[User Guide](docs/USER_GUIDE.md)

---

## License

MIT License. 
