# Naboo High-Level Usage Guide

`Naboo` is a 9-channel digital output controller (`CHANNEL_COUNT = 9`, channels `1..=9`) driven over USB using SCPI commands. It separates **step queueing**, **execution triggering**, and **live state / queue inspection**.

---

## How It Works at a High Level

1. **Clear or stage steps:** Queue `ON` or `OFF` steps (`state` + optional `duration_ms`) into per-channel buffers (`queues[0..9]`, up to `256` steps each). Queueing alone does not change output pins.
2. **Inspect before running (optional):** Query `DIGital:QUEue?` to verify the buffered `(state, duration_ms)` sequence for a channel.
3. **Set repetition (optional):** Call `DIGital:REPeat <ch>,<count>` to play a channel's sequence several times. The default is `1` (run once), and `0` repeats until aborted.
4. **Trigger execution:** Send `DIGital:EXECute` to start every channel that has queued steps, or `DIGital:EXECute <ch>` to start just one. The selected channels are marked in `execution_bitmap` and their queues (plus repeat counts) are dispatched to the channel worker tasks via `signals`. Channels that are already running are not disturbed.
5. **Monitor & query state:** Poll `DIGital:EXECute:STATe?` for active execution bits (`0` when idle) and query `DIGital:STATe?` for live pin states (`0` or `1` from `gpio_bitmap`).
6. **Reset queues:** Call `DIGital:CLEar` to clear all channel queues (and restore every repeat count to `1`) when done or before staging a new sequence.
7. **Reset one queue:** Call `DIGital:RESet <ch>` to clear the queue and repeat count of a single channel without touching the others.
8. **Abort execution:** Call `DIGital:EXECute:ABORt` to stop every running channel, or `DIGital:EXECute:ABORt <ch>` to stop just one. Aborted channels return to LOW. Queues and repeat counts are kept.

---

## Quick Command Reference

| Command | Purpose | Key Parameters | Typical Output |
| :--- | :--- | :--- | :--- |
| `*IDN?` | Identify instrument | None | `HenriqueDomiciano,Naboo,0001,1.0.0` |
| `DIGital:ON` | Queue a HIGH (`1`) step | `<ch>[,<duration_ms>]` | None (queues step) |
| `DIGital:OFF` | Queue a LOW (`0`) step | `<ch>[,<duration_ms>]` | None (queues step) |
| `DIGital:QUEue?` | Read queued steps | `<ch>` | `0` or `<state>,<ms>,...` |
| `DIGital:REPeat` | Set how many times a channel's queue runs (`0` = until aborted, default `1`) | `<ch>,<count>` | None |
| `DIGital:REPeat?` | Read a channel's repeat count | `<ch>` | `<count>` |
| `DIGital:EXECute` | Start queued runs (all channels, or one) | `[<ch>]` (omit = all) | None (sets `execution_bitmap`) |
| `DIGital:EXECute:STATe?` | Read active run bitmask | None | `0` (idle) or bitmask (`1..=511`) |
| `DIGital:EXECute:ABORt` | Stop running channel(s) and drive them LOW | `[<ch>]` (omit = all) | None (clears the channel's bit in `execution_bitmap`) |
| `DIGital:STATe?` | Read live pin state | `<ch>` | `0` or `1` |
| `DIGital:RESet` | Clear the queue and repeat count of one channel | `<ch>` | None |
| `DIGital:CLEar` | Clear all channel queues and repeat counts | None | None |

---

## Typical Workflows

### 1. Basic Pulse on a Single Channel

```text
*IDN?
DIGital:CLEar
DIGital:ON 1,250
DIGital:OFF 1,250
DIGital:EXECute
DIGital:EXECute:STATe?
DIGital:STATe? 1
```

### 2. Basic Abort on a Single Channel

```text
DIGital:ON 1,5000
DIGital:OFF 1,5000
DIGital:EXECute
DIGital:EXECute:ABORt 1     # stop channel 1 early
DIGital:EXECute:STATe?      # bit 1 is now cleared
```

### 3. Repeating a Pattern

```text
DIGital:CLEar
DIGital:ON 1,100
DIGital:OFF 1,400
DIGital:REPeat 1,10         # 10 cycles, 5 s in total
DIGital:EXECute 1
DIGital:EXECute:STATe?      # stays non-zero until all 10 cycles finish
```

### 4. Repeat Until Stopped

```text
DIGital:CLEar
DIGital:ON 2,50
DIGital:OFF 2,50
DIGital:REPeat 2,0          # 0 = repeat forever
DIGital:EXECute 2
DIGital:EXECute:ABORt 2     # the only way to stop it
```

### 5. Running Channels Independently

```text
DIGital:ON 1,2000
DIGital:OFF 1,0
DIGital:ON 2,500
DIGital:OFF 2,0
DIGital:EXECute 1           # start channel 1 only
DIGital:EXECute 2           # start channel 2 while channel 1 is still running
DIGital:EXECute:STATe?      # bit mask shows both channels (3)
```