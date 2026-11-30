# Naboo High-Level Usage Guide

`Naboo` is a 9-channel digital output controller (`CHANNEL_COUNT = 9`, channels `1..=9`) driven over USB using SCPI commands. It separates **step queueing**, **execution triggering**, and **live state / queue inspection**.

---

## How It Works at a High Level

1. **Clear or stage steps:** Queue `ON` or `OFF` steps (`state` + optional `duration_ms`) into per-channel buffers (`queues[0..9]`, up to `256` steps each). Queueing alone does not change output pins.
2. **Inspect before running (optional):** Query `DIGital#:QUEue?` to verify the buffered `(state, duration_ms)` sequence for a channel.
3. **Trigger execution:** Send `DIGital:EXECute` to latch an active channel bitmask into `execution_bitmap` and dispatch cloned queues to channel worker tasks via `signals`.
4. **Monitor & query state:** Poll `DIGital:EXECute:STATe?` for active execution bits (`0` when idle) and query `DIGital#:STATe?` for live pin states (`0` or `1` from `gpio_bitmap`).
5. **Reset queues:** Call `DIGital:CLEar` to clear all channel queues when done or before staging a new sequence.

---

## Quick Command Reference

| Command | Purpose | Key Parameters | Typical Output |
| :--- | :--- | :--- | :--- |
| `*IDN?` | Identify instrument | None | `HenriqueDomiciano,Naboo,0001,1.0.0` |
| `DIGital#:ON` | Queue a HIGH (`1`) step | `<ch>[,<duration_ms>]` | None (queues step) |
| `DIGital#:OFF` | Queue a LOW (`0`) step | `<ch>[,<duration_ms>]` | None (queues step) |
| `DIGital#:QUEue?` | Read queued steps | `<ch>` | `0` or `<state>,<ms>,...` |
| `DIGital:EXECute` | Start queued channel runs | None | Sets `execution_bitmap` |
| `DIGital:EXECute:STATe?` | Read active run bitmask | None | `0` (idle) or bitmask (`1..=511`) |
| `DIGital#:STATe?` | Read live pin state | `<ch>` | `0` or `1` |
| `DIGital:CLEar` | Clear all channel queues | None | None |

---

## Typical Workflows

### 1. Basic Pulse on a Single Channel

```text
*IDN?
DIGital:CLEar
DIGital#:ON 1,250
DIGital#:OFF 1,250
DIGital:EXECute
DIGital:EXECute:STATe?
DIGital#:STATe? 1