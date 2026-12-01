#![no_std]
#![no_main]
use {defmt_rtt as _, panic_probe as _};

use ::scpi::tree::Node;
use arrayvec::ArrayVec;
use embassy_executor::Spawner;
use embassy_rp::usb::InterruptHandler as UsbInterruptHandler;
use embassy_rp::{
    bind_interrupts,
    gpio::{Level, Output},
    peripherals::USB,
};
use embassy_sync::signal::Signal;
use portable_atomic::AtomicU32;
use static_cell::StaticCell;

mod drivers;
mod scpi;
mod tasks;

use crate::scpi::instrument::{
    AbortSignal, CmdDigAbort, CmdDigClearQueue, CmdDigExecStateQuery, CmdDigQueueQuery,
    CmdDigRepeat, CHANNEL_COUNT,
};
use crate::{
    drivers::usb::UsbStack,
    scpi::instrument::{
        CmdDigClear, CmdDigExec, CmdDigQuery, CmdDigState, CmdIdn, GpioState, Instrument,
    },
    tasks::{
        gpio::worker_gpio,
        usb::{usb_scpi_task, usb_task},
    },
};

#[defmt::panic_handler]
fn defmt_panic() -> ! {
    cortex_m::asm::udf()
}

bind_interrupts!(struct Irqs {
    USBCTRL_IRQ => UsbInterruptHandler<USB>;
});

static GPIO_BITMAP: AtomicU32 = AtomicU32::new(0);

static EXECUTION_BITMAP: AtomicU32 = AtomicU32::new(0);

static SIGNAL_CELL: StaticCell<[GpioState; CHANNEL_COUNT]> = StaticCell::new();

static ABORT_SIGNAL_CELL: StaticCell<[AbortSignal; CHANNEL_COUNT]> = StaticCell::new();

static INSTRUMENT_CELL: StaticCell<Instrument<'static>> = StaticCell::new();

const SCPI_THREE: &Node<Instrument> = &Node::root(&[
    Node::Leaf {
        name: b"*IDN?",
        handler: &CmdIdn,
        default: true,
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
    let p = embassy_rp::init(Default::default());

    let led = Output::new(p.PIN_25, Level::Low);
    tasks::blink::spawn(spawner, led);

    let usb_stack = UsbStack::new(p.USB, Irqs);

    let signals: &'static [GpioState; CHANNEL_COUNT] =
        SIGNAL_CELL.init([const { Signal::new() }; CHANNEL_COUNT]);

    let abort_signals: &'static [AbortSignal; CHANNEL_COUNT] =
        ABORT_SIGNAL_CELL.init([const { Signal::new() }; CHANNEL_COUNT]);
    let gpio_channels = [
        Output::new(p.PIN_2, Level::Low),
        Output::new(p.PIN_3, Level::Low),
        Output::new(p.PIN_4, Level::Low),
        Output::new(p.PIN_5, Level::Low),
        Output::new(p.PIN_6, Level::Low),
        Output::new(p.PIN_7, Level::Low),
        Output::new(p.PIN_8, Level::Low),
        Output::new(p.PIN_9, Level::Low),
        Output::new(p.PIN_10, Level::Low),
    ];

    let instrument: &mut Instrument<'static> = INSTRUMENT_CELL.init(Instrument {
        queues: core::array::from_fn(|_| heapless::Vec::new()),
        errors: ArrayVec::new(),
        signals,
        repeats: [1; CHANNEL_COUNT],
        abort_signal: abort_signals,
        gpio_bitmap: &GPIO_BITMAP,
        execution_bitmap: &EXECUTION_BITMAP,
    });

    for (channel, gpio) in gpio_channels.into_iter().enumerate() {
        spawner.spawn(
            worker_gpio(
                channel,
                gpio,
                &signals[channel],
                &abort_signals[channel],
                &GPIO_BITMAP,
                &EXECUTION_BITMAP,
            )
            .expect("Error spawning"),
        )
    }

    spawner.spawn(usb_task(usb_stack.usb).expect("Error Spawning USB"));
    spawner.spawn(usb_scpi_task(usb_stack.class, instrument).expect("Error Spawning Instrument"));

    loop {
        embassy_time::Timer::after_secs(1).await;
    }
}
