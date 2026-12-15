#![no_std]
#![no_main]
use {defmt_rtt as _, panic_probe as _};

use ::scpi::tree::Node;
use arrayvec::ArrayVec;
use embassy_executor::Spawner;
use embassy_sync::signal::Signal;
use portable_atomic::AtomicU32;
use static_cell::StaticCell;

mod bsp;
mod drivers;
mod scpi;
mod tasks;

use crate::bsp::{Board, BoardSupport as _};
use crate::scpi::instrument::{
    AbortSignal, CmdCls, CmdDigAbort, CmdDigClear, CmdDigClearQueue, CmdDigExec,
    CmdDigExecStateQuery, CmdDigQuery, CmdDigQueueQuery, CmdDigRepeat, CmdDigState, CmdIdn,
    CmdOpcQuery, CmdRst, CmdSystErrQuery, GpioState, Instrument, CHANNEL_COUNT, QUEUES,
};

#[defmt::panic_handler]
fn defmt_panic() -> ! {
    cortex_m::asm::udf()
}

static GPIO_BITMAP: AtomicU32 = AtomicU32::new(0);

static EXECUTION_BITMAP: AtomicU32 = AtomicU32::new(0);

static SIGNAL_CELL: StaticCell<[GpioState; CHANNEL_COUNT]> = StaticCell::new();

static ABORT_SIGNAL_CELL: StaticCell<[AbortSignal; CHANNEL_COUNT]> = StaticCell::new();

static INSTRUMENT_CELL: StaticCell<Instrument<'static>> = StaticCell::new();

pub const SCPI_THREE: &Node<Instrument> = &Node::root(&[
    // IEEE 488.2 Common Commands
    Node::Leaf {
        name: b"*IDN?",
        handler: &CmdIdn,
        default: true,
    },
    Node::Leaf {
        name: b"*RST",
        handler: &CmdRst,
        default: false,
    },
    Node::Leaf {
        name: b"*CLS",
        handler: &CmdCls,
        default: false,
    },
    Node::Leaf {
        name: b"*OPC?",
        handler: &CmdOpcQuery,
        default: false,
    },
    Node::Branch {
        name: b"SYSTem",
        sub: &[Node::Leaf {
            name: b"ERRor",
            handler: &CmdSystErrQuery,
            default: false,
        }],
        default: false,
    },
    Node::Branch {
        name: b"DIGital",
        sub: &[
            Node::Leaf {
                name: b"ON",
                handler: &CmdDigState(true),
                default: false,
            },
            Node::Leaf {
                name: b"OFF",
                handler: &CmdDigState(false),
                default: false,
            },
            Node::Leaf {
                name: b"STATe",
                handler: &CmdDigQuery,
                default: false,
            },
            Node::Leaf {
                name: b"QUEue",
                handler: &CmdDigQueueQuery,
                default: false,
            },
            Node::Leaf {
                name: b"CLEar",
                handler: &CmdDigClear,
                default: false,
            },
            Node::Leaf {
                name: b"RESet",
                handler: &CmdDigClearQueue,
                default: false,
            },
            Node::Leaf {
                name: b"REPeat",
                handler: &CmdDigRepeat,
                default: false,
            },
            Node::Branch {
                name: b"EXECute",
                sub: &[
                    Node::Leaf {
                        name: b"",
                        handler: &CmdDigExec,
                        default: true,
                    },
                    Node::Leaf {
                        name: b"STATe",
                        handler: &CmdDigExecStateQuery,
                        default: false,
                    },
                    Node::Leaf {
                        name: b"ABORt",
                        handler: &CmdDigAbort,
                        default: false,
                    },
                ],
                default: false,
            },
        ],
        default: false,
    },
]);

#[embassy_executor::main]
async fn main(spawner: Spawner) {
    let signals: &'static [GpioState; CHANNEL_COUNT] =
        SIGNAL_CELL.init([const { Signal::new() }; CHANNEL_COUNT]);

    let abort_signals: &'static [AbortSignal; CHANNEL_COUNT] =
        ABORT_SIGNAL_CELL.init([const { Signal::new() }; CHANNEL_COUNT]);

    let instrument: &mut Instrument<'static> = INSTRUMENT_CELL.init(Instrument {
        queues: &QUEUES,
        errors: ArrayVec::new(),
        signals,
        repeats: [1; CHANNEL_COUNT],
        abort_signal: abort_signals,
        gpio_bitmap: &GPIO_BITMAP,
        execution_bitmap: &EXECUTION_BITMAP,
    });
    let board = Board::init_default();
    board.spawn_tasks(
        spawner,
        instrument,
        signals,
        abort_signals,
        &QUEUES,
        &GPIO_BITMAP,
        &EXECUTION_BITMAP,
    );
    loop {
        embassy_time::Timer::after_secs(1).await;
    }
}
